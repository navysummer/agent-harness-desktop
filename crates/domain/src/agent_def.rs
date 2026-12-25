//! Subagent definitions (P1.5 "Skills 管理"): markdown files with YAML
//! frontmatter (`name`, `description`, optional `tools`) that the kernel
//! loads as child agents.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentDef {
    pub name: String,
    #[serde(default)]
    pub description: String,
    /// Full markdown body (without frontmatter).
    #[serde(default)]
    pub body: String,
}

impl AgentDef {
    pub fn validate(&self) -> Result<(), String> {
        if self.name.trim().is_empty() {
            return Err("name is required".into());
        }
        if self
            .name
            .chars()
            .any(|c| c.is_whitespace() || c == '/' || c == '\\')
        {
            return Err("name must not contain whitespace or path separators".into());
        }
        Ok(())
    }

    #[must_use]
    pub fn to_markdown(&self) -> String {
        let mut out = String::from("---\n");
        out.push_str("name: ");
        out.push_str(self.name.trim());
        out.push('\n');
        if !self.description.trim().is_empty() {
            out.push_str("description: ");
            out.push_str(self.description.trim());
            out.push('\n');
        }
        out.push_str("---\n\n");
        out.push_str(&self.body);
        out
    }
}

/// Parses one `*.md` agent definition; files without frontmatter keep an
/// empty description and the stem as name.
#[must_use]
pub fn parse_agent_markdown(stem: &str, contents: &str) -> AgentDef {
    let Some(rest) = contents.strip_prefix("---\n") else {
        return AgentDef {
            name: stem.to_owned(),
            description: String::new(),
            body: contents.to_owned(),
        };
    };
    let Some(end) = rest.find("\n---") else {
        return AgentDef {
            name: stem.to_owned(),
            description: String::new(),
            body: contents.to_owned(),
        };
    };
    let frontmatter = &rest[..end];
    let body = rest[end + 4..].trim_start_matches('\n').to_owned();
    let mut name = stem.to_owned();
    let mut description = String::new();
    for line in frontmatter.lines() {
        if let Some(value) = line.strip_prefix("name:") {
            value.trim().clone_into(&mut name);
        } else if let Some(value) = line.strip_prefix("description:") {
            value.trim().clone_into(&mut description);
        }
    }
    AgentDef {
        name,
        description,
        body,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_frontmatter() {
        let def = AgentDef {
            name: "reviewer".into(),
            description: "read-only reviewer".into(),
            body: "You are a reviewer.".into(),
        };
        let md = def.to_markdown();
        let parsed = parse_agent_markdown("reviewer", &md);
        assert_eq!(parsed, def);
    }

    #[test]
    fn plain_markdown_keeps_stem() {
        let parsed = parse_agent_markdown("plain", "no frontmatter here");
        assert_eq!(parsed.name, "plain");
        assert_eq!(parsed.description.len(), 0);
        assert_eq!(parsed.body, "no frontmatter here");
    }

    #[test]
    fn rejects_path_traversal_names() {
        let def = AgentDef {
            name: "../evil".into(),
            description: String::new(),
            body: String::new(),
        };
        assert!(def.validate().is_err());
    }
}
