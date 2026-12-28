//! Ports: persistence of multi-kernel orchestration plans (P2-13).

use ah_domain::{OrchestrationPlan, Result};

/// Loads and saves orchestration plans (atomic + backup).
pub trait OrchestrationStore: Send + Sync {
    fn load(&self) -> Result<Vec<OrchestrationPlan>>;

    fn save(&self, plans: &[OrchestrationPlan]) -> Result<()>;
}
