//! MCP server configuration entries (P1.5): the shape pi persists in
//! `mcp.json` under `mcpServers`.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct McpServer {
    pub name: String,
    /// Stdio transport: executable to spawn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub args: Vec<String>,
    /// HTTP transport: server URL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

impl McpServer {
    #[must_use]
    pub fn transport_label(&self) -> String {
        if let Some(url) = &self.url {
            url.clone()
        } else if let Some(command) = &self.command {
            if self.args.is_empty() {
                command.clone()
            } else {
                format!("{command} {}", self.args.join(" "))
            }
        } else {
            String::new()
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.name.trim().is_empty() {
            return Err("name is required".into());
        }
        if self.url.is_none() && self.command.is_none() {
            return Err("either url or command is required".into());
        }
        Ok(())
    }
}
