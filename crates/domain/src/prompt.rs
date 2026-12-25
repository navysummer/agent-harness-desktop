//! Prompt templates (P1.5): reusable prompt snippets managed by the app.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PromptTemplate {
    /// Stable id (name slug).
    pub id: String,
    pub name: String,
    pub text: String,
}

impl PromptTemplate {
    pub fn validate(&self) -> Result<(), String> {
        if self.id.trim().is_empty() {
            return Err("id is required".into());
        }
        if self.name.trim().is_empty() {
            return Err("name is required".into());
        }
        if self.text.trim().is_empty() {
            return Err("text is required".into());
        }
        Ok(())
    }
}
