//! Ports: persistence of multi-kernel orchestration plans (P2-13).

use ah_domain::{OrchestrationPlan, Result};

/// Appends finished orchestration runs (JSONL) so results survive a restart.
pub trait OrchestrationRunStore: Send + Sync {
    /// Appends one finished run.
    fn append(&self, record: &ah_domain::PlanRunRecord) -> Result<()>;

    /// Most recent runs, newest first (at most `limit`).
    fn recent(&self, limit: usize) -> Result<Vec<ah_domain::PlanRunRecord>>;
}

/// Loads and saves orchestration plans (atomic + backup).
pub trait OrchestrationStore: Send + Sync {
    fn load(&self) -> Result<Vec<OrchestrationPlan>>;

    fn save(&self, plans: &[OrchestrationPlan]) -> Result<()>;
}
