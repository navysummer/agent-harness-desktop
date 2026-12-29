//! Per-kernel configuration the generic CLIs keep in their own files: MCP
//! servers and subagent definitions.
//!
//! Only the kernels whose formats are known are wired (`mcp_config`,
//! `agents_dir`); the others keep the trait defaults, which report the
//! feature as unsupported instead of pretending to write a config.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use ah_domain::{AgentDef, Error, McpServer, Result, ScannedMcp, parse_agent_markdown};

/// How a kernel's MCP configuration file is formatted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum McpFlavor {
    /// JSON object with an `mcpServers` map (`claude.json`, `settings.json`).
    Json,
    /// TOML table (`config.toml` → `[mcp_servers.<name>]`).
    Toml,
    /// `OpenCode`: `opencode.json` → `mcp` map, entries
    /// `{ "type": "local", "command": [...] }` / `{ "type": "remote", "url": ... }`.
    Opencode,
    /// Hermes: `config.yaml` → `mcp_servers` map, entries
    /// `{ "command": ..., "args": [...], "env": {...} }` (stdio) or
    /// `{ "url": ..., "headers": {...} }` (HTTP).
    Yaml,
    /// JSONC (JSON5-flavoured) document, plain `mcpServers`-style entries;
    /// used for the `OpenClaw` kernel (`openclaw.json` → `mcp.servers`);
    /// it parses comments/JSON5 on read and is written back as plain JSON.
    Jsonc,
    /// Antigravity (`agy`): `mcp_config.json` → `mcpServers` map, HTTP entries
    /// keyed by `serverUrl` (plus `headers`) instead of `url`.
    Antigravity,
    /// the `DeepSeek` Harness (`dsh`): the active profile's `cordis.patch.yml` — a
    /// YAML list of loader rows. A managed MCP server is a row
    /// `{ id: "mcp-server-<name>", name: "@deepseek-ai/dsh-mcp-manager/server",
    /// config: { serverName, transport: stdio | streamable-http, … } }`.
    Dsh,
    /// `ZCode`: `config.json` → `mcp.servers` map, entries carry an explicit
    /// `type`: `{ "type": "stdio", "command": …, "args": […] }` or
    /// `{ "type": "http" | "sse", "url": …, "headers": {…} }`.
    Zcode,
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

/// The config key holding the kernel's default model.
///
/// `Pi`-derived CLIs (`StepCode`) use `defaultModel`; the others use `model`.
#[must_use]
pub fn model_key(id: &str) -> &'static str {
    match id {
        "stepcode" => "defaultModel",
        _ => "model",
    }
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
        "kimi-code" => Some(McpConfig {
            file: "~/.kimi-code/mcp.json",
            key: "mcpServers",
            flavor: McpFlavor::Json,
        }),
        "opencode" => Some(McpConfig {
            file: "~/.config/opencode/opencode.json",
            key: "mcp",
            flavor: McpFlavor::Opencode,
        }),
        "hermes" => Some(McpConfig {
            file: "~/.hermes/config.yaml",
            key: "mcp_servers",
            flavor: McpFlavor::Yaml,
        }),
        "stepcode" => Some(McpConfig {
            file: "~/.stepcode/config.toml",
            key: "mcp_servers",
            flavor: McpFlavor::Toml,
        }),
        "minimax-code" => Some(McpConfig {
            file: "~/.minimax-code/mcp.json",
            key: "mcpServers",
            flavor: McpFlavor::Json,
        }),
        "grok-build" => Some(McpConfig {
            file: "~/.grok/config.toml",
            key: "mcp_servers",
            flavor: McpFlavor::Toml,
        }),
        "antigravity" => Some(McpConfig {
            file: "~/.gemini/config/mcp_config.json",
            key: "mcpServers",
            flavor: McpFlavor::Antigravity,
        }),
        "oh-my-pi" => Some(McpConfig {
            file: "~/.omp/agent/mcp.json",
            key: "mcpServers",
            flavor: McpFlavor::Json,
        }),
        "openclaw" => Some(McpConfig {
            file: "~/.openclaw/openclaw.json",
            key: "mcp.servers",
            flavor: McpFlavor::Jsonc,
        }),
        // ZCode keeps MCP servers in its runtime config under `mcp.servers`;
        // `~/.zcode/cli/config.json` is the user-level file (the CLI also
        // accepts a workspace `<workspace>/.zcode/config.json`).
        "zcode" => Some(McpConfig {
            file: "~/.zcode/cli/config.json",
            key: "mcp.servers",
            flavor: McpFlavor::Zcode,
        }),
        _ => None,
    }
}

/// Project-scoped MCP file of `id` (Claude Code reads `.mcp.json` from the
/// project root). `None` means the kernel has no project scope.
#[must_use]
pub fn project_mcp_file(id: &str) -> Option<&'static str> {
    match id {
        // Claude Code and MiniMax Code both read their project MCP servers
        // from `.mcp.json` (mcode's `--project` / `approve` / `list` confirm it).
        // Oh My Pi's discovery falls back to standalone `mcp.json` / `.mcp.json`
        // in the project root (`discovery/mcp-json.ts`).
        "claude-code" | "minimax-code" | "oh-my-pi" => Some(".mcp.json"),
        "kimi-code" => Some(".kimi-code/mcp.json"),
        // ZCode's workspace config lives in `<workspace>/.zcode/config.json`
        // with the same `mcp.servers` key as the user-level file.
        "zcode" => Some(".zcode/config.json"),
        _ => None,
    }
}

/// Directory (home-relative) holding `*.md` subagent definitions.
#[must_use]
pub fn agents_dir(id: &str) -> Option<&'static str> {
    match id {
        "claude-code" => Some("~/.claude/agents"),
        // ZCode reads `join(storageRoot, "agents")` where the default
        // `storage.dir` is `~/.zcode` (`bootstrap/src/subagents.ts`).
        "zcode" => Some("~/.zcode/agents"),
        _ => None,
    }
}

/// MCP config of the `dsh` profile patch (the only kernel whose
/// MCP target is resolved dynamically; `file`/`key` are unused).
///
#[must_use]
pub fn dsh_mcp_config() -> McpConfig {
    McpConfig {
        file: "",
        key: "",
        flavor: McpFlavor::Dsh,
    }
}

/// The loader-row name dsh declares managed MCP servers with.
const DSH_MCP_ROW_NAME: &str = "@deepseek-ai/dsh-mcp-manager/server";

/// The active dsh profile's `cordis.patch.yml`, when a profile exists.
///
/// dsh has no single global MCP file: each `~/.dsh/profiles/<name>/` keeps a
/// `cordis.patch.yml` (top-level YAML list of loader rows; `!!js` expressions
/// allowed) and MCP servers are declared as `dsh-mcp-manager/server` rows
/// (verified from the `@deepseek-ai/dsh-mcp-manager` docs bundled with the
/// dsh npm package). The most recently touched profile wins; a patch file
/// that contains `!!js` expressions is refused by the writer (they cannot be
/// preserved).
#[must_use]
pub fn dsh_profile_patch(home: &Path) -> Option<PathBuf> {
    let profiles = home.join(".dsh").join("profiles");
    let entries = std::fs::read_dir(&profiles).ok()?;
    let mut best: Option<(PathBuf, std::time::SystemTime)> = None;
    for entry in entries.flatten() {
        if !entry.file_type().is_ok_and(|t| t.is_dir()) {
            continue;
        }
        let patch = entry.path().join("cordis.patch.yml");
        let mtime = std::fs::metadata(&patch)
            .or_else(|_| std::fs::metadata(entry.path()))
            .ok()?
            .modified()
            .ok()?;
        if best.as_ref().is_none_or(|(_, newest)| mtime > *newest) {
            best = Some((patch, mtime));
        }
    }
    best.map(|(path, _)| path)
}

/// Reads the MCP servers of one file.
pub fn read_servers(path: &Path, config: &McpConfig) -> Result<Vec<McpServer>> {
    let Some(bytes) = ah_infra::read_optional(path).map_err(|e| read_io(&e))? else {
        return Ok(Vec::new());
    };
    let text = String::from_utf8(bytes)
        .map_err(|_| Error::Storage(format!("{} is not UTF-8", path.display())))?;
    // A 0-byte file (created by a CLI, no servers yet) holds no servers.
    if text.trim().is_empty() {
        return Ok(Vec::new());
    }
    let root = match config.flavor {
        McpFlavor::Json | McpFlavor::Antigravity | McpFlavor::Zcode => serde_json::from_str(&text)
            .map_err(|e| Error::InvalidProfile(format!("parsing {}: {e}", path.display())))?,
        McpFlavor::Opencode | McpFlavor::Jsonc => parse_jsonc(&text, path)?,
        McpFlavor::Toml => {
            let table: toml::Table = toml::from_str(&text)
                .map_err(|e| Error::InvalidProfile(format!("parsing {}: {e}", path.display())))?;
            serde_json::to_value(table)
                .map_err(|e| Error::Storage(format!("converting {}: {e}", path.display())))?
        }
        McpFlavor::Yaml | McpFlavor::Dsh => {
            let value: serde_yaml::Value = serde_yaml::from_str(&text)
                .map_err(|e| Error::InvalidProfile(format!("parsing {}: {e}", path.display())))?;
            serde_yaml_to_json(value)?
        }
    };
    if config.flavor == McpFlavor::Dsh && root.is_null() {
        return Ok(Vec::new());
    }
    if config.flavor == McpFlavor::Dsh {
        return Ok(dsh_read_servers(&root));
    }
    let Some(map) = value_at(&root, config.key).and_then(serde_json::Value::as_object) else {
        return Ok(Vec::new());
    };
    Ok(read_servers_from_map(map, config.flavor))
}

/// Decodes an already-extracted server map into [`McpServer`]s. Kept out of
/// [`read_servers`] so the public function stays under the line limit.
fn read_servers_from_map(
    map: &serde_json::Map<String, serde_json::Value>,
    flavor: McpFlavor,
) -> Vec<McpServer> {
    map.iter()
        .filter_map(|(name, entry)| entry.as_object().map(|e| (name, e)))
        .map(|(name, entry)| match flavor {
            // OpenCode: `{ "type": "local", "command": ["npx", "-y", …] }`
            // or `{ "type": "remote", "url": … }`.
            McpFlavor::Opencode => {
                let command = entry
                    .get("command")
                    .and_then(serde_json::Value::as_array)
                    .map_or_else(Vec::new, |parts| {
                        parts
                            .iter()
                            .filter_map(|part| part.as_str().map(str::to_owned))
                            .collect::<Vec<_>>()
                    });
                McpServer {
                    name: name.clone(),
                    command: command.first().cloned(),
                    args: command.iter().skip(1).cloned().collect(),
                    url: entry
                        .get("url")
                        .and_then(serde_json::Value::as_str)
                        .map(str::to_owned),
                }
            }
            // Antigravity keys HTTP entries by `serverUrl` (verified from
            // `agy mcp add` output).
            McpFlavor::Antigravity => {
                let url = entry
                    .get("serverUrl")
                    .and_then(serde_json::Value::as_str)
                    .or_else(|| entry.get("url").and_then(serde_json::Value::as_str))
                    .map(str::to_owned);
                McpServer {
                    name: name.clone(),
                    command: entry
                        .get("command")
                        .and_then(serde_json::Value::as_str)
                        .map(str::to_owned),
                    args: entry
                        .get("args")
                        .and_then(serde_json::Value::as_array)
                        .map_or_else(Vec::new, |a| {
                            a.iter()
                                .filter_map(|v| v.as_str().map(str::to_owned))
                                .collect()
                        }),
                    url,
                }
            }
            _ => McpServer {
                name: name.clone(),
                command: entry
                    .get("command")
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_owned),
                args: entry
                    .get("args")
                    .and_then(serde_json::Value::as_array)
                    .map_or_else(Vec::new, |a| {
                        a.iter()
                            .filter_map(|v| v.as_str().map(str::to_owned))
                            .collect()
                    }),
                url: entry
                    .get("url")
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_owned),
            },
        })
        .collect()
}

/// Decodes dsh profile-patch rows into MCP servers (rows named
/// `dsh-mcp-manager/server` carry the server in `config`).
fn dsh_read_servers(root: &serde_json::Value) -> Vec<McpServer> {
    let Some(rows) = root.as_array() else {
        return Vec::new();
    };
    let mut servers = Vec::new();
    for row in rows {
        if row.get("name").and_then(serde_json::Value::as_str) != Some(DSH_MCP_ROW_NAME) {
            continue;
        }
        let Some(entry) = row.get("config") else {
            continue;
        };
        let id = row
            .get("id")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("mcp-server")
            .trim_start_matches("mcp-server-")
            .to_owned();
        let name = entry
            .get("serverName")
            .and_then(serde_json::Value::as_str)
            .unwrap_or(&id)
            .to_owned();
        let url = entry
            .get("url")
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned);
        servers.push(McpServer {
            name,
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
            url,
        });
    }
    servers
}

/// Follows a dot-separated key (`mcp.servers`) inside a JSON document;
/// single-segment keys behave as before.
fn value_at<'a>(root: &'a serde_json::Value, key: &str) -> Option<&'a serde_json::Value> {
    let mut cursor = root;
    for segment in key.split('.') {
        cursor = cursor.get(segment)?;
    }
    Some(cursor)
}

/// Mutable variant of [`value_at`]; intermediates must be objects.
fn value_at_mut<'a>(
    root: &'a mut serde_json::Value,
    key: &str,
) -> Option<&'a mut serde_json::Value> {
    let segments: Vec<&str> = key.split('.').collect();
    let mut cursor = root;
    for segment in &segments[..segments.len() - 1] {
        let object = cursor.as_object_mut()?;
        if object.get(*segment).is_none() {
            object.insert((*segment).to_owned(), serde_json::json!({}));
        }
        cursor = object.get_mut(*segment)?;
    }
    let object = cursor.as_object_mut()?;
    let last = segments.last()?;
    if object.get(*last).is_none() {
        object.insert((*last).to_owned(), serde_json::json!({}));
    }
    object.get_mut(*last)
}

/// Adds or replaces one server, preserving every other key in the file.
pub fn write_server(path: &Path, config: &McpConfig, server: &McpServer) -> Result<()> {
    server.validate().map_err(Error::InvalidProfile)?;
    let mut root = read_root(path, config)?;
    if config.flavor == McpFlavor::Dsh {
        dsh_upsert_row(&mut root, server)?;
        write_root(path, config, &root)?;
        return Ok(());
    }
    // Omit absent fields: TOML has no `null`, and both formats are happier
    // without empty noise.
    let entry = match config.flavor {
        McpFlavor::Opencode => {
            if let Some(url) = &server.url {
                serde_json::json!({ "type": "remote", "url": url })
            } else {
                let mut command: Vec<&str> = Vec::new();
                if let Some(first) = &server.command {
                    command.push(first);
                }
                command.extend(server.args.iter().map(String::as_str));
                serde_json::json!({ "type": "local", "command": command })
            }
        }
        McpFlavor::Antigravity => match &server.url {
            Some(url) => serde_json::json!({ "serverUrl": url }),
            None => json_entry(server),
        },
        McpFlavor::Json | McpFlavor::Jsonc | McpFlavor::Toml | McpFlavor::Yaml => {
            json_entry(server)
        }
        // ZCode entries carry an explicit transport: `type: "stdio"` with
        // `command`/`args`, or `type: "http"` with `url`.
        McpFlavor::Zcode => {
            if let Some(url) = &server.url {
                serde_json::json!({ "type": "http", "url": url })
            } else {
                let mut entry = json_entry(server);
                if let Some(object) = entry.as_object_mut() {
                    object.insert("type".into(), serde_json::json!("stdio"));
                }
                entry
            }
        }
        // dsh rows are written by `dsh_upsert_row` above.
        McpFlavor::Dsh => unreachable!(),
    };
    let map = value_at_mut(&mut root, config.key).ok_or_else(|| {
        Error::InvalidProfile(format!("{} 缺少键 {}", path.display(), config.key))
    })?;
    if !map.is_object() {
        *map = serde_json::json!({});
    }
    let map = map.as_object_mut().ok_or_else(|| {
        Error::InvalidProfile(format!("{}: `{}` 不是对象", path.display(), config.key))
    })?;
    map.insert(server.name.clone(), entry);
    write_root(path, config, &root)
}

/// Default entry shape: `{ "command", "args" }` / `{ "url" }`.
fn json_entry(server: &McpServer) -> serde_json::Value {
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
    serde_json::Value::Object(entry)
}

/// Replaces (or appends) the dsh loader row that declares `server`.
fn dsh_upsert_row(root: &mut serde_json::Value, server: &McpServer) -> Result<()> {
    let rows = root
        .as_array_mut()
        .ok_or_else(|| Error::InvalidProfile("cordis.patch.yml 顶层不是列表，无法写入".into()))?;
    let id = format!("mcp-server-{}", server.name);
    let mut entry = serde_json::Map::new();
    entry.insert("serverName".into(), serde_json::json!(server.name));
    if let Some(url) = &server.url {
        entry.insert("transport".into(), serde_json::json!("streamable-http"));
        entry.insert("url".into(), serde_json::json!(url));
    } else {
        entry.insert("transport".into(), serde_json::json!("stdio"));
        entry.insert(
            "command".into(),
            serde_json::json!(server.command.as_deref().unwrap_or_default()),
        );
        if !server.args.is_empty() {
            entry.insert("args".into(), serde_json::json!(server.args));
        }
    }
    let row = serde_json::json!({ "id": id, "name": DSH_MCP_ROW_NAME, "config": entry });
    if let Some(existing) = rows
        .iter_mut()
        .find(|r| r.get("id").is_some_and(|v| v == &id))
    {
        *existing = row;
    } else {
        rows.push(row);
    }
    Ok(())
}

/// Removes one server; unknown names are a no-op.
pub fn remove_server(path: &Path, config: &McpConfig, name: &str) -> Result<()> {
    if !path.exists() {
        return Ok(());
    }
    let mut root = read_root(path, config)?;
    if config.flavor == McpFlavor::Dsh {
        if let Some(rows) = root.as_array_mut() {
            rows.retain(|row| {
                row.get("name").and_then(serde_json::Value::as_str) != Some(DSH_MCP_ROW_NAME)
                    || !dsh_row_matches(row, name)
            });
        }
    } else if let Some(map) =
        value_at_mut(&mut root, config.key).and_then(serde_json::Value::as_object_mut)
    {
        map.remove(name);
    }
    write_root(path, config, &root)
}

/// Whether a dsh loader row declares the named server (by `config.serverName`
/// or its `mcp-server-<name>` id).
fn dsh_row_matches(row: &serde_json::Value, name: &str) -> bool {
    row.get("config")
        .and_then(|c| c.get("serverName"))
        .and_then(serde_json::Value::as_str)
        .is_some_and(|v| v == name)
        || row
            .get("id")
            .and_then(serde_json::Value::as_str)
            .is_some_and(|id| id == format!("mcp-server-{name}"))
}

/// Reads the file as a JSON value (empty object when missing).
fn read_root(path: &Path, config: &McpConfig) -> Result<serde_json::Value> {
    let Some(bytes) = ah_infra::read_optional(path).map_err(|e| read_io(&e))? else {
        return Ok(serde_json::json!({}));
    };
    let text = String::from_utf8(bytes)
        .map_err(|_| Error::Storage(format!("{} is not UTF-8", path.display())))?;
    if text.trim().is_empty() {
        return Ok(if config.flavor == McpFlavor::Dsh {
            serde_json::json!([])
        } else {
            serde_json::json!({})
        });
    }
    match config.flavor {
        McpFlavor::Json | McpFlavor::Antigravity | McpFlavor::Zcode => serde_json::from_str(&text)
            .map_err(|e| Error::InvalidProfile(format!("parsing {}: {e}", path.display()))),
        // OpenCode reads JSONC (comments allowed); comments are not preserved
        // when the app writes the file back. OpenClaw's `openclaw.json` is
        // parsed the same way (its JSON5 superset reads fine).
        McpFlavor::Opencode | McpFlavor::Jsonc => parse_jsonc(&text, path),
        McpFlavor::Toml => {
            let table: toml::Table = toml::from_str(&text)
                .map_err(|e| Error::InvalidProfile(format!("parsing {}: {e}", path.display())))?;
            serde_json::to_value(table)
                .map_err(|e| Error::Storage(format!("converting {}: {e}", path.display())))
        }
        McpFlavor::Yaml => {
            let value: serde_yaml::Value = serde_yaml::from_str(&text)
                .map_err(|e| Error::InvalidProfile(format!("parsing {}: {e}", path.display())))?;
            serde_yaml_to_json(value)
        }
        // A missing/empty patch file is an empty row list.
        McpFlavor::Dsh => {
            if text.trim().is_empty() {
                return Ok(serde_json::json!([]));
            }
            let value: serde_yaml::Value = serde_yaml::from_str(&text)
                .map_err(|e| Error::InvalidProfile(format!("parsing {}: {e}", path.display())))?;
            let json = serde_yaml_to_json(value)?;
            Ok(if json.is_null() {
                serde_json::json!([])
            } else {
                json
            })
        }
    }
}

/// Converts a `serde_yaml::Value` into a `serde_json::Value` (the generic
/// MCP code only ever deals in JSON).
fn serde_yaml_to_json(value: serde_yaml::Value) -> Result<serde_json::Value> {
    Ok(match value {
        serde_yaml::Value::Null => serde_json::Value::Null,
        serde_yaml::Value::Bool(b) => serde_json::Value::Bool(b),
        serde_yaml::Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                serde_json::Value::Number(i.into())
            } else if let Some(u) = n.as_u64() {
                serde_json::Value::Number(u.into())
            } else if let Some(f) = n.as_f64() {
                serde_json::Number::from_f64(f)
                    .map(serde_json::Value::Number)
                    .ok_or_else(|| Error::Storage("non-finite YAML number".into()))?
            } else {
                return Err(Error::Storage("unrepresentable YAML number".into()));
            }
        }
        serde_yaml::Value::String(s) => serde_json::Value::String(s),
        serde_yaml::Value::Sequence(seq) => serde_json::Value::Array(
            seq.into_iter()
                .map(serde_yaml_to_json)
                .collect::<Result<Vec<_>>>()?,
        ),
        serde_yaml::Value::Mapping(map) => serde_json::Value::Object(
            map.into_iter()
                .map(|(k, v)| {
                    let key = match k {
                        serde_yaml::Value::String(s) => s,
                        other => serde_yaml_to_json(other)?.to_string(),
                    };
                    Ok((key, serde_yaml_to_json(v)?))
                })
                .collect::<Result<serde_json::Map<String, serde_json::Value>>>()?,
        ),
        serde_yaml::Value::Tagged(tagged) => serde_yaml_to_json(tagged.value)?,
    })
}

/// Converts a `serde_json::Value` into a `serde_yaml::Value` for YAML output.
fn json_to_serde_yaml(value: &serde_json::Value) -> serde_yaml::Value {
    match value {
        serde_json::Value::Null => serde_yaml::Value::Null,
        serde_json::Value::Bool(b) => serde_yaml::Value::Bool(*b),
        serde_json::Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                serde_yaml::Value::Number(i.into())
            } else if let Some(u) = n.as_u64() {
                serde_yaml::Value::Number(u.into())
            } else if let Some(f) = n.as_f64() {
                serde_yaml::Value::Number(f.into())
            } else {
                serde_yaml::Value::Number(0_u64.into())
            }
        }
        serde_json::Value::String(s) => serde_yaml::Value::String(s.clone()),
        serde_json::Value::Array(a) => {
            serde_yaml::Value::Sequence(a.iter().map(json_to_serde_yaml).collect())
        }
        serde_json::Value::Object(o) => serde_yaml::Value::Mapping(
            o.iter()
                .map(|(k, v)| (serde_yaml::Value::String(k.clone()), json_to_serde_yaml(v)))
                .collect(),
        ),
    }
}

/// Removes `//` and `/* */` comments from a JSONC document without touching
/// string literals.
fn strip_jsonc(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    let mut in_string = false;
    let mut escaped = false;
    while let Some(ch) = chars.next() {
        if in_string {
            out.push(ch);
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
            continue;
        }
        match ch {
            '"' => {
                in_string = true;
                out.push(ch);
            }
            '/' if chars.peek() == Some(&'/') => {
                for next in chars.by_ref() {
                    if next == '\n' {
                        out.push('\n');
                        break;
                    }
                }
            }
            '/' if chars.peek() == Some(&'*') => {
                chars.next();
                let mut prev = ' ';
                for next in chars.by_ref() {
                    if prev == '*' && next == '/' {
                        break;
                    }
                    prev = next;
                }
            }
            _ => out.push(ch),
        }
    }
    out
}

/// Parses a JSONC document (JSON with comments, as `OpenCode` reads it).
/// Falls back to quoting bare JSON5-style keys so lenient files still load.
fn parse_jsonc(text: &str, path: &Path) -> Result<serde_json::Value> {
    let cleaned = strip_trailing_commas(&strip_jsonc(text));
    if let Ok(value) = serde_json::from_str(&cleaned) {
        return Ok(value);
    }
    let quoted = quote_bare_keys(&cleaned);
    serde_json::from_str(&quoted)
        .map_err(|e| Error::InvalidProfile(format!("parsing {}: {e}", path.display())))
}

/// Drops commas that directly precede a closing `}` / `]` (JSON5
/// convenience that strict JSON rejects), leaving string literals intact.
fn strip_trailing_commas(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_string = false;
    let mut escaped = false;
    for ch in text.chars() {
        if in_string {
            out.push(ch);
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
            continue;
        }
        match ch {
            '"' => {
                in_string = true;
                out.push(ch);
            }
            '}' | ']' => {
                let mut k = out.len();
                while k > 0 {
                    // `out` holds only `chars()`-iterated text; pop one char at a time.
                    let c = out.pop().unwrap();
                    if c == ',' {
                        break;
                    }
                    if !c.is_whitespace() {
                        out.push(c);
                        break;
                    }
                    k -= 1;
                }
                out.push(ch);
            }
            _ => out.push(ch),
        }
    }
    out
}

/// Quotes unquoted object keys (`{ mcp: { servers: … } }` →
/// `{ "mcp": { "servers": … } }`) so JSON5-style files parse as JSON.
/// Bare value literals (`true`, `null`, …) are left untouched.
fn quote_bare_keys(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    let mut in_string = false;
    let mut escaped = false;
    while i < chars.len() {
        let ch = chars[i];
        if in_string {
            out.push(ch);
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
            i += 1;
            continue;
        }
        let is_ident = ch.is_ascii_alphabetic() || matches!(ch, '_' | '$');
        if !is_ident {
            out.push(ch);
            i += 1;
            continue;
        }
        let start = i;
        while i < chars.len() && (chars[i].is_ascii_alphanumeric() || matches!(chars[i], '_' | '$'))
        {
            i += 1;
        }
        let word: String = chars[start..i].iter().collect();
        let mut j = i;
        while j < chars.len() && (chars[j] == ' ' || chars[j] == '\t' || chars[j] == '\n') {
            j += 1;
        }
        if j < chars.len() && chars[j] == ':' {
            out.push('"');
            out.push_str(&word);
            out.push('"');
        } else {
            out.push_str(&word);
        }
    }
    out
}

/// Writes the root back in the file's own format (atomic + backup).
fn write_root(path: &Path, config: &McpConfig, root: &serde_json::Value) -> Result<()> {
    let text = match config.flavor {
        McpFlavor::Json
        | McpFlavor::Opencode
        | McpFlavor::Jsonc
        | McpFlavor::Antigravity
        | McpFlavor::Zcode => serde_json::to_string_pretty(root)
            .map_err(|e| Error::Storage(format!("serialising {}: {e}", path.display())))?,
        McpFlavor::Toml => {
            let table: toml::Table = serde_json::from_value(root.clone())
                .map_err(|e| Error::Storage(format!("converting {}: {e}", path.display())))?;
            toml::to_string_pretty(&table)
                .map_err(|e| Error::Storage(format!("serialising {}: {e}", path.display())))?
        }
        McpFlavor::Yaml => {
            let value = json_to_serde_yaml(root);
            serde_yaml::to_string(&value)
                .map_err(|e| Error::Storage(format!("serialising {}: {e}", path.display())))?
        }
        // Refuse to rewrite a patch that carries `!!js` expressions: the tag
        // cannot round-trip through serde_yaml and would be lost silently.
        McpFlavor::Dsh => {
            if let Ok(original) = std::fs::read_to_string(path)
                && original.contains("!!js")
            {
                return Err(Error::Storage(format!(
                    "{} 包含 !!js 表达式，重写会丢失它们；请手工编辑该文件",
                    path.display()
                )));
            }
            if !root.is_array() {
                return Err(Error::InvalidProfile(
                    "cordis.patch.yml 顶层不是列表".into(),
                ));
            }
            let value = json_to_serde_yaml(root);
            serde_yaml::to_string(&value)
                .map_err(|e| Error::Storage(format!("serialising {}: {e}", path.display())))?
        }
    };
    ah_infra::atomic_write_with_backup(path, text.as_bytes()).map_err(|e| read_io(&e))
}

/// Which kernel's provider layout to read/write.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProviderFlavor {
    /// Claude Code: `settings.json` → `env.ANTHROPIC_*`.
    ClaudeCode,
    /// Codex: `config.toml` → `model_provider` + `[model_providers.<id>]`.
    Codex,
    /// Gemini CLI: `~/.gemini/.env` → `GEMINI_API_KEY` /
    /// `GOOGLE_GEMINI_BASE_URL` / `GEMINI_MODEL`.
    Gemini,
}

/// Provider layout of `id`, when the app knows how to write it.
#[must_use]
pub fn provider_flavor(id: &str) -> Option<ProviderFlavor> {
    match id {
        "claude-code" => Some(ProviderFlavor::ClaudeCode),
        "codex" => Some(ProviderFlavor::Codex),
        "gemini-cli" => Some(ProviderFlavor::Gemini),
        _ => None,
    }
}

/// The file `flavor` reads/writes its provider settings from (per kernel the
/// layout is fixed; `ClaudeCode`/`Codex` are their primary config, Gemini's
/// credentials live in a dotenv file).
#[must_use]
pub fn provider_path(flavor: ProviderFlavor, home: &Path) -> PathBuf {
    match flavor {
        ProviderFlavor::ClaudeCode => home.join(".claude").join("settings.json"),
        ProviderFlavor::Codex => home.join(".codex").join("config.toml"),
        ProviderFlavor::Gemini => home.join(".gemini").join(".env"),
    }
}

/// Writes `profile` (and its key, when given) into the kernel's native config,
/// preserving everything else (atomic + backup).
pub fn write_provider(
    flavor: ProviderFlavor,
    path: &Path,
    profile: &ah_domain::ProviderProfile,
    api_key: Option<&str>,
) -> Result<()> {
    match flavor {
        ProviderFlavor::ClaudeCode => {
            if !profile.base_url.trim().is_empty() {
                write_setting(
                    path,
                    "env.ANTHROPIC_BASE_URL",
                    &serde_json::json!(profile.base_url.trim()),
                )?;
            }
            if let Some(key) = api_key.filter(|key| !key.trim().is_empty()) {
                write_setting(
                    path,
                    "env.ANTHROPIC_AUTH_TOKEN",
                    &serde_json::json!(key.trim()),
                )?;
            }
            if !profile.model.trim().is_empty() {
                write_setting(
                    path,
                    "env.ANTHROPIC_MODEL",
                    &serde_json::json!(profile.model.trim()),
                )?;
            }
            Ok(())
        }
        ProviderFlavor::Codex => {
            write_setting(path, "model_provider", &serde_json::json!(profile.id))?;
            if !profile.model.trim().is_empty() {
                write_setting(path, "model", &serde_json::json!(profile.model.trim()))?;
            }
            let mut entry = serde_json::Map::new();
            entry.insert("name".into(), serde_json::json!(profile.name));
            if !profile.base_url.trim().is_empty() {
                entry.insert(
                    "base_url".into(),
                    serde_json::json!(profile.base_url.trim()),
                );
            }
            entry.insert("env_key".into(), serde_json::json!("OPENAI_API_KEY"));
            write_setting(
                path,
                &format!("model_providers.{}", profile.id),
                &serde_json::Value::Object(entry),
            )
        }
        ProviderFlavor::Gemini => {
            if !profile.base_url.trim().is_empty() {
                write_dotenv_line(path, "GOOGLE_GEMINI_BASE_URL", profile.base_url.trim())?;
            }
            if let Some(key) = api_key.filter(|key| !key.trim().is_empty()) {
                write_dotenv_line(path, "GEMINI_API_KEY", key.trim())?;
            }
            if !profile.model.trim().is_empty() {
                write_dotenv_line(path, "GEMINI_MODEL", profile.model.trim())?;
            }
            Ok(())
        }
    }
}

/// Reads the providers the kernel already has configured (ids are
/// `native:`-prefixed, never persisted by the app).
pub fn read_providers(
    flavor: ProviderFlavor,
    path: &Path,
) -> Result<Vec<ah_domain::ProviderProfile>> {
    if flavor == ProviderFlavor::Gemini {
        return read_gemini_providers(path);
    }
    let settings = read_settings(path)?;
    match flavor {
        ProviderFlavor::ClaudeCode => {
            let env = settings.get("env");
            let base_url = env
                .and_then(|env| env.get("ANTHROPIC_BASE_URL"))
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default();
            let has_token = env
                .and_then(|env| env.get("ANTHROPIC_AUTH_TOKEN"))
                .and_then(serde_json::Value::as_str)
                .is_some_and(|token| !token.is_empty());
            if base_url.is_empty() && !has_token {
                return Ok(Vec::new());
            }
            let model = env
                .and_then(|env| env.get("ANTHROPIC_MODEL"))
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default();
            Ok(vec![ah_domain::ProviderProfile {
                id: "native:claude-env".into(),
                name: "Claude Code 环境变量".into(),
                base_url: base_url.to_owned(),
                api_key_ref: String::new(),
                api_key_expr: "$ANTHROPIC_AUTH_TOKEN".into(),
                model: model.to_owned(),
                notes: "读取自 ~/.claude/settings.json".into(),
                active: true,
                updated_at: None,
            }])
        }
        ProviderFlavor::Codex => {
            let active = settings
                .get("model_provider")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default();
            let model = settings
                .get("model")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default();
            let Some(providers) = settings
                .get("model_providers")
                .and_then(serde_json::Value::as_object)
            else {
                return Ok(Vec::new());
            };
            Ok(providers
                .iter()
                .map(|(key, entry)| ah_domain::ProviderProfile {
                    id: format!("native:{key}"),
                    name: entry
                        .get("name")
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or(key)
                        .to_owned(),
                    base_url: entry
                        .get("base_url")
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or_default()
                        .to_owned(),
                    api_key_ref: String::new(),
                    api_key_expr: entry
                        .get("env_key")
                        .and_then(serde_json::Value::as_str)
                        .map_or_else(String::new, |key| format!("${key}")),
                    model: if key == active {
                        model.to_owned()
                    } else {
                        String::new()
                    },
                    notes: "读取自 ~/.codex/config.toml".into(),
                    active: key == active,
                    updated_at: None,
                })
                .collect())
        }
        ProviderFlavor::Gemini => unreachable!("handled above"),
    }
}

/// Reads the Gemini CLI `.env` file into a single native provider profile when
/// any of its keys are present.
fn read_gemini_providers(path: &Path) -> Result<Vec<ah_domain::ProviderProfile>> {
    let values = read_dotenv(path)?;
    let base_url = values
        .get("GOOGLE_GEMINI_BASE_URL")
        .cloned()
        .unwrap_or_default();
    let has_key = values.get("GEMINI_API_KEY").is_some_and(|v| !v.is_empty());
    if base_url.is_empty() && !has_key {
        return Ok(Vec::new());
    }
    let model = values.get("GEMINI_MODEL").cloned().unwrap_or_default();
    Ok(vec![ah_domain::ProviderProfile {
        id: "native:gemini-env".into(),
        name: "Gemini CLI 环境变量".into(),
        base_url,
        api_key_ref: String::new(),
        api_key_expr: "$GEMINI_API_KEY".into(),
        model,
        notes: "读取自 ~/.gemini/.env".into(),
        active: true,
        updated_at: None,
    }])
}

/// Switches the kernel's default to one of its existing native providers.
pub fn activate_native_provider(
    flavor: ProviderFlavor,
    path: &Path,
    provider_key: &str,
    model: &str,
) -> Result<()> {
    match flavor {
        ProviderFlavor::ClaudeCode => {
            if !model.trim().is_empty() {
                write_setting(
                    path,
                    "env.ANTHROPIC_MODEL",
                    &serde_json::json!(model.trim()),
                )?;
            }
            Ok(())
        }
        ProviderFlavor::Codex => {
            write_setting(path, "model_provider", &serde_json::json!(provider_key))?;
            if !model.trim().is_empty() {
                write_setting(path, "model", &serde_json::json!(model.trim()))?;
            }
            Ok(())
        }
        ProviderFlavor::Gemini => {
            if !model.trim().is_empty() {
                write_dotenv_line(path, "GEMINI_MODEL", model.trim())?;
            }
            Ok(())
        }
    }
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
    let mut found: Vec<ScannedMcp> = Vec::new();
    let mut report = |label: String, server: McpServer| {
        if !found.iter().any(|s| s.server.name == server.name) {
            found.push(ScannedMcp {
                source: label,
                server,
            });
        }
    };
    for (label, path, key, flavor) in external_mcp_candidates(&app_support, home) {
        let config = McpConfig {
            file: "",
            key,
            flavor,
        };
        for server in read_servers(&path, &config).unwrap_or_default() {
            report(label.clone(), server);
        }
    }
    for server in scan_dsh_mcp_from(home) {
        report("DeepSeek Harness".to_owned(), server);
    }
    found
}

/// The known external MCP files, in report order (first tool wins on
/// duplicate names).
fn external_mcp_candidates(
    app_support: &Path,
    home: &Path,
) -> Vec<(String, PathBuf, &'static str, McpFlavor)> {
    let json = |label: &str, path: PathBuf| (label.to_owned(), path, "mcpServers", McpFlavor::Json);
    vec![
        json(
            "Claude Desktop",
            app_support
                .join("Claude")
                .join("claude_desktop_config.json"),
        ),
        json("Cursor", home.join(".cursor").join("mcp.json")),
        json(
            "Windsurf",
            home.join(".codeium")
                .join("windsurf")
                .join("mcp_config.json"),
        ),
        (
            "VS Code".to_owned(),
            app_support.join("Code").join("User").join("mcp.json"),
            "servers",
            McpFlavor::Json,
        ),
        json("Pi", home.join(".pi").join("agent").join("mcp.json")),
        json("Claude Code", home.join(".claude.json")),
        (
            "Codex".to_owned(),
            home.join(".codex").join("config.toml"),
            "mcp_servers",
            McpFlavor::Toml,
        ),
        json("Gemini CLI", home.join(".gemini").join("settings.json")),
        json("MiniMax Code", home.join(".minimax-code").join("mcp.json")),
        json("Kimi Code", home.join(".kimi-code").join("mcp.json")),
        (
            "OpenCode".to_owned(),
            home.join(".config").join("opencode").join("opencode.json"),
            "mcp",
            McpFlavor::Opencode,
        ),
        (
            "Hermes".to_owned(),
            home.join(".hermes").join("config.yaml"),
            "mcp_servers",
            McpFlavor::Yaml,
        ),
        (
            "StepCode".to_owned(),
            home.join(".stepcode").join("config.toml"),
            "mcp_servers",
            McpFlavor::Toml,
        ),
        (
            "Grok Build".to_owned(),
            home.join(".grok").join("config.toml"),
            "mcp_servers",
            McpFlavor::Toml,
        ),
        (
            "Antigravity".to_owned(),
            home.join(".gemini").join("config").join("mcp_config.json"),
            "mcpServers",
            McpFlavor::Antigravity,
        ),
        json("Oh My Pi", home.join(".omp").join("agent").join("mcp.json")),
        (
            "OpenClaw".to_owned(),
            home.join(".openclaw").join("openclaw.json"),
            "mcp.servers",
            McpFlavor::Jsonc,
        ),
        (
            "ZCode".to_owned(),
            home.join(".zcode").join("cli").join("config.json"),
            "mcp.servers",
            McpFlavor::Zcode,
        ),
    ]
}

/// Servers declared in the `cordis.patch.yml` loader rows of every `dsh`
/// profile under `~/.dsh/profiles`.
fn scan_dsh_mcp_from(home: &Path) -> Vec<McpServer> {
    let Ok(profiles) = std::fs::read_dir(home.join(".dsh").join("profiles")) else {
        return Vec::new();
    };
    let mut servers = Vec::new();
    for entry in profiles.flatten() {
        if !entry.file_type().is_ok_and(|t| t.is_dir()) {
            continue;
        }
        let patch = entry.path().join("cordis.patch.yml");
        let config = McpConfig {
            file: "",
            key: "",
            flavor: McpFlavor::Dsh,
        };
        servers.extend(read_servers(&patch, &config).unwrap_or_default());
    }
    servers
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

/// The characters that may appear unquoted in a dotenv value.
const DOTENV_SAFE: &str = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789_./:@-";

/// One `KEY=value` (or `export KEY=value`) line, values unquoted.
fn dotenv_line(line: &str) -> Option<(String, String)> {
    let t = line.trim();
    if t.is_empty() || t.starts_with('#') {
        return None;
    }
    let rest = match t.strip_prefix("export ") {
        Some(stripped) => stripped.trim_start(),
        None => t,
    };
    let eq = rest.find('=')?;
    let key = rest[..eq].trim().to_string();
    if key.is_empty() {
        return None;
    }
    let mut value = rest[eq + 1..].trim().to_string();
    if value.len() >= 2
        && ((value.starts_with('"') && value.ends_with('"'))
            || (value.starts_with('\'') && value.ends_with('\'')))
    {
        let inner = &value[1..value.len() - 1];
        value = if value.starts_with('"') {
            inner.replace("\\\"", "\"").replace("\\\\", "\\")
        } else {
            inner.to_string()
        };
    }
    Some((key, value))
}

/// Quotes a dotenv value only when it holds characters that need it.
fn dotenv_quote(value: &str) -> String {
    let needs = !value.is_empty()
        && value
            .bytes()
            .any(|b| !DOTENV_SAFE.contains(b as char) || b < 32 || b == 127);
    if needs {
        let escaped = value.replace('\\', "\\\\").replace('"', "\\\"");
        format!("\"{escaped}\"")
    } else {
        value.to_string()
    }
}

/// Reads a dotenv file into a `key` → `value` map (a missing file reads empty).
pub fn read_dotenv(path: &Path) -> Result<BTreeMap<String, String>> {
    let Some(bytes) = ah_infra::read_optional(path).map_err(|e| read_io(&e))? else {
        return Ok(BTreeMap::new());
    };
    let text = String::from_utf8(bytes)
        .map_err(|_| Error::Storage(format!("{} is not UTF-8", path.display())))?;
    let mut map = BTreeMap::new();
    for line in text.lines() {
        if let Some((key, value)) = dotenv_line(line) {
            map.insert(key, value);
        }
    }
    Ok(map)
}

/// Adds or replaces one `KEY=value` line in a dotenv file, preserving every
/// other line (atomic + backup).
pub fn write_dotenv_line(path: &Path, key: &str, value: &str) -> Result<()> {
    if key.trim().is_empty() {
        return Err(Error::InvalidProfile("dotenv key is required".into()));
    }
    let existing = ah_infra::read_optional(path).map_err(|e| read_io(&e))?;
    let lines: Vec<String> = match existing {
        Some(bytes) => String::from_utf8(bytes)
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect(),
        None => Vec::new(),
    };
    let mut out: Vec<String> = lines
        .into_iter()
        .filter(|line| dotenv_line(line).is_none_or(|(line_key, _)| line_key != key))
        .collect();
    out.push(format!("{key}={}", dotenv_quote(value)));
    let text = format!("{}\n", out.join("\n"));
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

    /// Real-machine smoke check: the newly wired formats must parse the
    /// files actually installed on this machine (skipped where absent).
    #[test]
    fn installed_kernel_mcp_files_parse() {
        let Some(home) = ah_infra::home_dir() else {
            return;
        };
        let antigravity = home.join(".gemini").join("config").join("mcp_config.json");
        if antigravity.exists() {
            read_servers(&antigravity, &mcp_config("antigravity").expect("config"))
                .expect("antigravity mcp_config.json parses");
        }
        if let Some(patch) = dsh_profile_patch(&home) {
            read_servers(&patch, &dsh_mcp_config()).expect("dsh profile patch parses");
        }
        let omp = home.join(".omp").join("agent").join("mcp.json");
        if omp.exists() {
            read_servers(&omp, &mcp_config("oh-my-pi").expect("config"))
                .expect("omp mcp.json parses");
        }
        let openclaw = home.join(".openclaw").join("openclaw.json");
        if openclaw.exists() {
            read_servers(&openclaw, &mcp_config("openclaw").expect("config"))
                .expect("openclaw.json parses");
        }
        let grok = home.join(".grok").join("config.toml");
        if grok.exists() {
            read_servers(&grok, &mcp_config("grok-build").expect("config"))
                .expect("grok config.toml parses");
        }
        let zcode = home.join(".zcode").join("cli").join("config.json");
        if zcode.exists() {
            read_servers(&zcode, &mcp_config("zcode").expect("config"))
                .expect("zcode config.json parses");
        }
        // The whole scan must not panic on a real home.
        let _ = scan_external_mcp_from(&home);
    }

    /// A 0-byte file (created by a CLI, no servers yet) reads as empty.
    #[test]
    fn zero_byte_file_reads_as_empty() {
        let dir = temp("empty");
        let json = dir.join("mcp.json");
        std::fs::write(&json, "").expect("write");
        let servers =
            read_servers(&json, &mcp_config("claude-code").expect("config")).expect("read");
        assert_eq!(servers, Vec::<ah_domain::McpServer>::new());
        let patch = dir.join("cordis.patch.yml");
        std::fs::write(&patch, "").expect("write");
        let dsh_servers = read_servers(&patch, &dsh_mcp_config()).expect("read");
        assert_eq!(dsh_servers, Vec::<ah_domain::McpServer>::new());
        // writing into the empty file must still work (root auto-created).
        write_server(
            &json,
            &mcp_config("claude-code").expect("config"),
            &McpServer {
                name: "fs".into(),
                command: Some("npx".into()),
                args: vec!["-y".into(), "fs-server".into()],
                url: None,
            },
        )
        .expect("write");
    }

    #[test]
    fn known_kernels_expose_their_formats() {
        assert!(mcp_config("claude-code").is_some());
        assert!(mcp_config("codex").is_some());
        assert!(mcp_config("gemini-cli").is_some());
        assert!(mcp_config("kimi-code").is_some());
        assert!(mcp_config("opencode").is_some());
        assert!(mcp_config("minimax-code").is_some());
        assert_eq!(project_mcp_file("claude-code"), Some(".mcp.json"));
        assert_eq!(project_mcp_file("minimax-code"), Some(".mcp.json"));
        assert_eq!(project_mcp_file("oh-my-pi"), Some(".mcp.json"));
        assert_eq!(project_mcp_file("codex"), None);
        assert_eq!(agents_dir("claude-code"), Some("~/.claude/agents"));
        assert_eq!(agents_dir("zcode"), Some("~/.zcode/agents"));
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
    fn hermes_mcp_servers_round_trip_in_yaml() {
        let dir = temp("hermes-yaml");
        let path = dir.join("config.yaml");
        std::fs::write(&path, "database:\n  journal_mode: wal\n").expect("seed");
        let config = mcp_config("hermes").expect("config");
        write_server(
            &path,
            &config,
            &McpServer {
                name: "time".into(),
                command: Some("uvx".into()),
                args: vec!["mcp-server-time".into()],
                url: None,
            },
        )
        .expect("write");
        write_server(
            &path,
            &config,
            &McpServer {
                name: "notion".into(),
                command: None,
                args: Vec::new(),
                url: Some("https://mcp.notion.com/mcp".into()),
            },
        )
        .expect("write");
        let servers = read_servers(&path, &config).expect("read");
        assert_eq!(servers.len(), 2);
        let time = servers.iter().find(|s| s.name == "time").expect("time");
        assert_eq!(time.command.as_deref(), Some("uvx"));
        assert_eq!(time.args, vec!["mcp-server-time"]);
        let notion = servers.iter().find(|s| s.name == "notion").expect("notion");
        assert_eq!(notion.url.as_deref(), Some("https://mcp.notion.com/mcp"));
        // Unrelated YAML keys survive.
        let raw = std::fs::read_to_string(&path).expect("read");
        assert!(
            raw.contains("journal_mode: wal"),
            "other keys survive: {raw}"
        );
        remove_server(&path, &config, "time").expect("remove");
        assert_eq!(read_servers(&path, &config).expect("read").len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn antigravity_uses_server_url_and_preserves_other_keys() {
        let dir = temp("antigravity");
        let path = dir.join("mcp_config.json");
        std::fs::write(
            &path,
            r#"{"mcpServers":{"fs":{"command":"npx","args":["fs"],"disabled":false}},"other":true}"#,
        )
        .expect("seed");
        let config = mcp_config("antigravity").expect("config");
        let servers = read_servers(&path, &config).expect("read");
        assert_eq!(servers.len(), 1);
        assert_eq!(servers[0].name, "fs");
        assert_eq!(servers[0].command.as_deref(), Some("npx"));
        write_server(
            &path,
            &config,
            &McpServer {
                name: "web".into(),
                command: None,
                args: Vec::new(),
                url: Some("https://web.test/mcp".into()),
            },
        )
        .expect("write");
        let back = read_servers(&path, &config).expect("read");
        let web = back.iter().find(|s| s.name == "web").expect("web");
        assert_eq!(web.url.as_deref(), Some("https://web.test/mcp"));
        // Unrelated keys survive; the written entry uses `serverUrl`.
        let raw: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).expect("read")).expect("json");
        assert_eq!(raw.get("other"), Some(&serde_json::json!(true)));
        assert_eq!(
            raw["mcpServers"]["web"]["serverUrl"],
            "https://web.test/mcp"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn openclaw_reads_nested_jsonc_and_writes_plain_json() {
        let dir = temp("openclaw");
        let path = dir.join("openclaw.json");
        std::fs::write(
            &path,
            "{\n  // channel settings\n  gateway: { port: 18789 },\n  mcp: { servers: { claw: { command: \"claw-mcp\" } } },\n}",
        )
        .expect("seed");
        let config = mcp_config("openclaw").expect("config");
        assert_eq!(config.key, "mcp.servers");
        let servers = read_servers(&path, &config).expect("read");
        assert_eq!(servers.len(), 1);
        assert_eq!(servers[0].name, "claw");
        assert_eq!(servers[0].command.as_deref(), Some("claw-mcp"));
        write_server(
            &path,
            &config,
            &McpServer {
                name: "remote".into(),
                command: None,
                args: Vec::new(),
                url: Some("https://remote.test/mcp".into()),
            },
        )
        .expect("write");
        let raw: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).expect("read")).expect("json");
        // The unrelated top-level key survives the comment-stripping rewrite.
        assert_eq!(raw["gateway"]["port"], 18789);
        assert_eq!(
            raw["mcp"]["servers"]["remote"]["url"],
            "https://remote.test/mcp"
        );
        remove_server(&path, &config, "claw").expect("remove");
        let back = read_servers(&path, &config).expect("read");
        assert_eq!(back.len(), 1);
        assert_eq!(back[0].name, "remote");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// `ZCode`: `~/.zcode/cli/config.json` → `mcp.servers`, entries carry an
    /// explicit `type` (`stdio` / `http`). Legacy `environment`/`enable` keys are
    /// normalised by the CLI itself, so only the canonical fields are read here.
    #[test]
    fn zcode_round_trips_typed_servers() {
        let dir = temp("zcode");
        let path = dir.join("config.json");
        std::fs::write(
            &path,
            r#"{
  "ui": { "locale": "zh-CN" },
  "mcp": { "servers": {
    "fs": { "type": "stdio", "command": "npx", "args": ["-y", "fs-server"] },
    "web": { "type": "http", "url": "https://zcode.test/mcp" }
  } }
}"#,
        )
        .expect("seed");
        let config = mcp_config("zcode").expect("config");
        assert_eq!(config.key, "mcp.servers");
        assert_eq!(project_mcp_file("zcode"), Some(".zcode/config.json"));
        let servers = read_servers(&path, &config).expect("read");
        assert_eq!(servers.len(), 2);
        let fs = servers.iter().find(|s| s.name == "fs").expect("fs");
        assert_eq!(fs.command.as_deref(), Some("npx"));
        assert_eq!(fs.args, vec!["-y", "fs-server"]);
        let web = servers.iter().find(|s| s.name == "web").expect("web");
        assert_eq!(web.url.as_deref(), Some("https://zcode.test/mcp"));
        // Writing a stdio server must include the `type` field the CLI expects.
        write_server(
            &path,
            &config,
            &McpServer {
                name: "git".into(),
                command: Some("uvx".into()),
                args: vec!["mcp-server-git".into()],
                url: None,
            },
        )
        .expect("write");
        let raw: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).expect("read")).expect("json");
        assert_eq!(raw["mcp"]["servers"]["git"]["type"], "stdio");
        assert_eq!(raw["mcp"]["servers"]["git"]["command"], "uvx");
        // Unrelated config survives.
        assert_eq!(raw["ui"]["locale"], "zh-CN");
        remove_server(&path, &config, "fs").expect("remove");
        let back = read_servers(&path, &config).expect("read");
        assert_eq!(back.len(), 2);
        assert!(back.iter().all(|s| s.name != "fs"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn dsh_profile_patch_rows_round_trip() {
        let dir = temp("dsh");
        let patch = dir.join("cordis.patch.yml");
        std::fs::write(
            &patch,
            "- id: keep\n  name: '@deepseek-ai/dsh-keep'\n  config: {foo: 1}\n",
        )
        .expect("seed");
        let config = dsh_mcp_config();
        assert_eq!(
            read_servers(&patch, &config).expect("read"),
            Vec::<McpServer>::new()
        );
        write_server(
            &patch,
            &config,
            &McpServer {
                name: "github".into(),
                command: Some("npx".into()),
                args: vec!["-y".into(), "@modelcontextprotocol/server-github".into()],
                url: None,
            },
        )
        .expect("write");
        let servers = read_servers(&patch, &config).expect("read");
        assert_eq!(servers.len(), 1);
        assert_eq!(servers[0].name, "github");
        assert_eq!(servers[0].command.as_deref(), Some("npx"));
        // The unrelated row survives the YAML rewrite.
        let raw = std::fs::read_to_string(&patch).expect("read");
        assert!(raw.contains("dsh-keep"), "other rows survive: {raw}");
        // An HTTP row round-trips through `url`.
        write_server(
            &patch,
            &config,
            &McpServer {
                name: "web".into(),
                command: None,
                args: Vec::new(),
                url: Some("https://web.test/mcp".into()),
            },
        )
        .expect("write");
        let servers = read_servers(&patch, &config).expect("read");
        let web = servers.iter().find(|s| s.name == "web").expect("web");
        assert_eq!(web.url.as_deref(), Some("https://web.test/mcp"));
        remove_server(&patch, &config, "github").expect("remove");
        let back = read_servers(&patch, &config).expect("read");
        assert_eq!(back.len(), 1);
        assert_eq!(back[0].name, "web");

        // Profiles are resolved by directory mtime under `~/.dsh/profiles`.
        let home = temp("dsh-home");
        let profile = home.join(".dsh/profiles");
        std::fs::create_dir_all(profile.join("work")).expect("dir");
        assert_eq!(
            dsh_profile_patch(&home).as_deref(),
            Some(profile.join("work").join("cordis.patch.yml").as_path())
        );
        // A patch carrying `!!js` expressions is refused (they would be lost).
        let js_patch = home.join(".dsh/profiles/work/cordis.patch.yml");
        std::fs::write(
            &js_patch,
            "- id: js\n  name: 'x'\n  config: {value: '!!js 1'}\n",
        )
        .expect("seed");
        assert!(
            write_server(
                &js_patch,
                &config,
                &McpServer {
                    name: "nope".into(),
                    command: Some("x".into()),
                    args: Vec::new(),
                    url: None,
                },
            )
            .is_err()
        );
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn kimi_code_and_opencode_servers_round_trip() {
        let dir = temp("more");
        // Kimi Code: `mcp.json` with an `mcpServers` map.
        let kimi = dir.join("kimi-mcp.json");
        let config = mcp_config("kimi-code").expect("kimi config");
        write_server(
            &kimi,
            &config,
            &McpServer {
                name: "fs".into(),
                command: Some("npx".into()),
                args: vec!["-y".into(), "fs".into()],
                url: None,
            },
        )
        .expect("write kimi");
        assert_eq!(read_servers(&kimi, &config).expect("read kimi").len(), 1);

        // OpenCode: `opencode.json` → `mcp` map with local/remote entries,
        // and the file may carry JSONC comments.
        let oc = dir.join("opencode.json");
        std::fs::write(&oc, "{\n  // user comment\n  \"theme\": \"dark\"\n}\n").expect("seed");
        let config = mcp_config("opencode").expect("opencode config");
        write_server(
            &oc,
            &config,
            &McpServer {
                name: "local".into(),
                command: Some("npx".into()),
                args: vec!["-y".into(), "tool".into()],
                url: None,
            },
        )
        .expect("write local");
        write_server(
            &oc,
            &config,
            &McpServer {
                name: "remote".into(),
                command: None,
                args: Vec::new(),
                url: Some("https://mcp.test/sse".into()),
            },
        )
        .expect("write remote");
        let servers = read_servers(&oc, &config).expect("read opencode");
        assert_eq!(servers.len(), 2);
        let local = servers.iter().find(|s| s.name == "local").expect("local");
        assert_eq!(local.command.as_deref(), Some("npx"));
        assert_eq!(local.args, vec!["-y".to_owned(), "tool".to_owned()]);
        let remote = servers.iter().find(|s| s.name == "remote").expect("remote");
        assert_eq!(remote.url.as_deref(), Some("https://mcp.test/sse"));
        // Other keys survive (the comment is dropped, which the docs note).
        let raw = std::fs::read_to_string(&oc).expect("read");
        assert!(raw.contains("dark"), "{raw}");
        remove_server(&oc, &config, "local").expect("remove");
        assert_eq!(read_servers(&oc, &config).expect("read").len(), 1);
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
        // The newer CLI formats are scanned too (JSON, JSONC, YAML, TOML).
        std::fs::create_dir_all(home.join(".kimi-code")).expect("dir");
        std::fs::write(
            home.join(".kimi-code/mcp.json"),
            r#"{"mcpServers":{"kimi_server":{"command":"kimi-mcp"}}}"#,
        )
        .expect("seed");
        std::fs::create_dir_all(home.join(".config/opencode")).expect("dir");
        std::fs::write(
            home.join(".config/opencode/opencode.json"),
            "{\n  // comment\n  \"mcp\": {\"oc_local\": {\"type\": \"local\", \"command\": [\"oc-mcp\", \"-y\"]}}\n}\n",
        )
        .expect("seed");
        std::fs::create_dir_all(home.join(".hermes")).expect("dir");
        std::fs::write(
            home.join(".hermes/config.yaml"),
            "mcp_servers:\n  hermes_remote:\n    url: https://hermes.test/mcp\n",
        )
        .expect("seed");
        std::fs::create_dir_all(home.join(".stepcode")).expect("dir");
        std::fs::write(
            home.join(".stepcode/config.toml"),
            "[mcp_servers.step_server]\ncommand = \"step-mcp\"\n",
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
        let by_name = |name: &str| {
            found
                .iter()
                .find(|s| s.server.name == name)
                .unwrap_or_else(|| panic!("missing {name}"))
        };
        let kimi = by_name("kimi_server");
        assert_eq!(kimi.source, "Kimi Code");
        assert_eq!(kimi.server.command.as_deref(), Some("kimi-mcp"));
        let oc = by_name("oc_local");
        assert_eq!(oc.source, "OpenCode");
        assert_eq!(oc.server.command.as_deref(), Some("oc-mcp"));
        assert_eq!(oc.server.args, vec!["-y".to_owned()]);
        let hermes = by_name("hermes_remote");
        assert_eq!(hermes.source, "Hermes");
        assert_eq!(
            hermes.server.url.as_deref(),
            Some("https://hermes.test/mcp")
        );
        let step = by_name("step_server");
        assert_eq!(step.source, "StepCode");
        assert_eq!(step.server.command.as_deref(), Some("step-mcp"));
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn external_mcp_scan_reads_newer_kernels() {
        let home = temp("scan-new");
        std::fs::create_dir_all(home.join(".grok")).expect("dir");
        std::fs::write(
            home.join(".grok/config.toml"),
            "[mcp_servers.grok_server]\ncommand = \"grok-mcp\"\n",
        )
        .expect("seed");
        std::fs::create_dir_all(home.join(".gemini/config")).expect("dir");
        std::fs::write(
            home.join(".gemini/config/mcp_config.json"),
            r#"{"mcpServers":{"ag_web":{"serverUrl":"https://ag.test/mcp"}}}"#,
        )
        .expect("seed");
        std::fs::create_dir_all(home.join(".omp/agent")).expect("dir");
        std::fs::write(
            home.join(".omp/agent/mcp.json"),
            r#"{"mcpServers":{"omp_server":{"command":"omp-mcp"}}}"#,
        )
        .expect("seed");
        std::fs::create_dir_all(home.join(".openclaw")).expect("dir");
        std::fs::write(
            home.join(".openclaw/openclaw.json"),
            "{\n  // OpenClaw accepts JSON5\n  mcp: { servers: { claw_server: { command: \"claw-mcp\" } } },\n}",
        )
        .expect("seed");
        std::fs::create_dir_all(home.join(".dsh/profiles/work")).expect("dir");
        std::fs::write(
            home.join(".dsh/profiles/work/cordis.patch.yml"),
            "- id: mcp-server-dsh_server\n  name: '@deepseek-ai/dsh-mcp-manager/server'\n  config: {serverName: dsh_server, transport: stdio, command: dsh-mcp}\n",
        )
        .expect("seed");

        let found = scan_external_mcp_from(&home);
        let by_name = |name: &str| {
            found
                .iter()
                .find(|s| s.server.name == name)
                .unwrap_or_else(|| panic!("missing {name}"))
        };
        let grok = by_name("grok_server");
        assert_eq!(grok.source, "Grok Build");
        assert_eq!(grok.server.command.as_deref(), Some("grok-mcp"));
        let ag = by_name("ag_web");
        assert_eq!(ag.source, "Antigravity");
        assert_eq!(ag.server.url.as_deref(), Some("https://ag.test/mcp"));
        let omp = by_name("omp_server");
        assert_eq!(omp.source, "Oh My Pi");
        assert_eq!(omp.server.command.as_deref(), Some("omp-mcp"));
        let claw = by_name("claw_server");
        assert_eq!(claw.source, "OpenClaw");
        assert_eq!(claw.server.command.as_deref(), Some("claw-mcp"));
        let dsh_server = by_name("dsh_server");
        assert_eq!(dsh_server.source, "DeepSeek Harness");
        assert_eq!(dsh_server.server.command.as_deref(), Some("dsh-mcp"));
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn claude_code_provider_writes_env_and_reads_it_back() {
        let dir = temp("provider-claude");
        let path = dir.join("settings.json");
        std::fs::write(&path, r#"{"theme":"dark"}"#).expect("seed");
        let flavor = provider_flavor("claude-code").expect("flavor");
        write_provider(
            flavor,
            &path,
            &ah_domain::ProviderProfile {
                id: "relay".into(),
                name: "Relay".into(),
                base_url: "https://relay.test/v1".into(),
                api_key_ref: String::new(),
                api_key_expr: String::new(),
                model: "claude-sonnet-4-5".into(),
                notes: String::new(),
                active: true,
                updated_at: None,
            },
            Some("sk-test"),
        )
        .expect("write");
        let raw: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).expect("read")).expect("json");
        assert_eq!(raw["theme"], "dark");
        assert_eq!(raw["env"]["ANTHROPIC_BASE_URL"], "https://relay.test/v1");
        assert_eq!(raw["env"]["ANTHROPIC_AUTH_TOKEN"], "sk-test");
        assert_eq!(raw["env"]["ANTHROPIC_MODEL"], "claude-sonnet-4-5");

        let providers = read_providers(flavor, &path).expect("read providers");
        assert_eq!(providers.len(), 1);
        assert_eq!(providers[0].id, "native:claude-env");
        assert_eq!(providers[0].base_url, "https://relay.test/v1");
        assert_eq!(providers[0].model, "claude-sonnet-4-5");
        assert!(providers[0].active);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn codex_provider_writes_model_providers_and_reads_them_back() {
        let dir = temp("provider-codex");
        let path = dir.join("config.toml");
        std::fs::write(&path, "approval_mode = \"auto\"\n").expect("seed");
        let flavor = provider_flavor("codex").expect("flavor");
        write_provider(
            flavor,
            &path,
            &ah_domain::ProviderProfile {
                id: "relay".into(),
                name: "Relay".into(),
                base_url: "https://relay.test/v1".into(),
                api_key_ref: String::new(),
                api_key_expr: String::new(),
                model: "gpt-5-codex".into(),
                notes: String::new(),
                active: true,
                updated_at: None,
            },
            None,
        )
        .expect("write");
        let raw = std::fs::read_to_string(&path).expect("read");
        assert!(raw.contains("approval_mode"), "other keys survive: {raw}");
        let providers = read_providers(flavor, &path).expect("read providers");
        assert_eq!(providers.len(), 1);
        assert_eq!(providers[0].id, "native:relay");
        assert_eq!(providers[0].base_url, "https://relay.test/v1");
        assert_eq!(providers[0].model, "gpt-5-codex");
        assert!(providers[0].active);

        // Switching to the existing native provider flips the default model.
        activate_native_provider(flavor, &path, "relay", "gpt-5").expect("activate");
        let providers = read_providers(flavor, &path).expect("read providers");
        assert_eq!(providers[0].model, "gpt-5");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn gemini_cli_provider_writes_dotenv_and_reads_it_back() {
        let dir = temp("provider-gemini");
        let path = dir.join(".env");
        std::fs::write(&path, "# existing\nOTHER_FLAG=1\n").expect("seed");
        let flavor = provider_flavor("gemini-cli").expect("flavor");
        write_provider(
            flavor,
            &path,
            &ah_domain::ProviderProfile {
                id: "relay".into(),
                name: "Relay".into(),
                base_url: "https://relay.test/v1".into(),
                api_key_ref: String::new(),
                api_key_expr: String::new(),
                model: "gemini-2.5-pro".into(),
                notes: String::new(),
                active: true,
                updated_at: None,
            },
            Some("gm-key"),
        )
        .expect("write");
        let raw = std::fs::read_to_string(&path).expect("read");
        assert!(raw.contains("OTHER_FLAG=1"), "other lines survive: {raw}");
        let values = read_dotenv(&path).expect("dotenv");
        assert_eq!(values.get("GEMINI_API_KEY"), Some(&"gm-key".to_owned()));
        assert_eq!(
            values.get("GOOGLE_GEMINI_BASE_URL"),
            Some(&"https://relay.test/v1".to_owned())
        );
        assert_eq!(
            values.get("GEMINI_MODEL"),
            Some(&"gemini-2.5-pro".to_owned())
        );

        let providers = read_providers(flavor, &path).expect("read providers");
        assert_eq!(providers.len(), 1);
        assert_eq!(providers[0].id, "native:gemini-env");
        assert_eq!(providers[0].base_url, "https://relay.test/v1");
        assert_eq!(providers[0].model, "gemini-2.5-pro");
        assert!(providers[0].active);

        // Re-writing replaces the existing key rather than duplicating it.
        activate_native_provider(flavor, &path, "gemini", "gemini-2.5-flash").expect("activate");
        let providers = read_providers(flavor, &path).expect("read providers");
        assert_eq!(providers[0].model, "gemini-2.5-flash");
        assert_eq!(
            read_dotenv(&path).expect("dotenv").get("GEMINI_API_KEY"),
            Some(&"gm-key".to_owned()),
            "the key line is preserved"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn dotenv_quotes_only_when_needed_and_round_trips() {
        let dir = temp("dotenv");
        let path = dir.join(".env");
        write_dotenv_line(&path, "PLAIN", "abc_123./:@-").expect("plain");
        write_dotenv_line(&path, "WITH SPACE", "a b c").expect("space");
        write_dotenv_line(&path, "WITH QUOTE", "say \"hi\"").expect("quote");
        let raw = std::fs::read_to_string(&path).expect("read");
        assert!(raw.contains("PLAIN=abc_123./:@-"), "unquoted: {raw}");
        let values = read_dotenv(&path).expect("dotenv");
        assert_eq!(values.get("PLAIN"), Some(&"abc_123./:@-".to_owned()));
        assert_eq!(values.get("WITH SPACE"), Some(&"a b c".to_owned()));
        assert_eq!(values.get("WITH QUOTE"), Some(&"say \"hi\"".to_owned()));
        // A missing file reads as empty and a write creates it.
        let missing = dir.join("nope.env");
        assert!(read_dotenv(&missing).expect("missing").is_empty());
        let _ = std::fs::remove_dir_all(&dir);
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
