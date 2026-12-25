//! Storage port for prompt templates (P1.5).

use ah_domain::{PromptTemplate, Result};

pub trait PromptStore: Send + Sync {
    fn load(&self) -> Result<Vec<PromptTemplate>>;
    fn save(&self, prompts: &[PromptTemplate]) -> Result<()>;
}
