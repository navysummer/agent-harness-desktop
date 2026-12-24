//! Registry of available kernel adapters and the "current kernel" choice
//! backing the settings page's kernel switcher.

use std::sync::Arc;

use ah_domain::{KernelDetection, KernelId};
use ah_ports::KernelAdapter;

#[derive(Debug, thiserror::Error)]
pub enum RegistryError {
    #[error("kernel `{0}` is already registered")]
    DuplicateKernel(String),
}

#[derive(Default)]
pub struct KernelRegistry {
    adapters: Vec<Arc<dyn KernelAdapter>>,
    active: Option<KernelId>,
}

impl KernelRegistry {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers an adapter. The first registered kernel does **not**
    /// automatically become active; the settings page sets it explicitly.
    pub fn register(
        &mut self,
        adapter: impl KernelAdapter + 'static,
    ) -> std::result::Result<(), RegistryError> {
        let adapter = Arc::new(adapter);
        if self.adapters.iter().any(|a| a.id() == adapter.id()) {
            return Err(RegistryError::DuplicateKernel(adapter.id().0));
        }
        self.adapters.push(adapter);
        Ok(())
    }

    #[must_use]
    pub fn get(&self, id: &KernelId) -> Option<Arc<dyn KernelAdapter>> {
        self.adapters.iter().find(|a| a.id() == *id).cloned()
    }

    #[must_use]
    pub fn all(&self) -> &[Arc<dyn KernelAdapter>] {
        &self.adapters
    }

    /// Probes every registered kernel; used by the settings page.
    #[must_use]
    pub fn detect_all(&self) -> Vec<KernelDetection> {
        self.adapters.iter().map(|a| a.detect()).collect()
    }

    /// Selects the kernel the workspace drives. Must be a registered kernel.
    pub fn set_active(&mut self, id: &KernelId) -> Result<(), ah_domain::Error> {
        if !self.adapters.iter().any(|a| a.id() == *id) {
            return Err(ah_domain::Error::UnknownKernel(id.0.clone()));
        }
        self.active = Some(id.clone());
        Ok(())
    }

    #[must_use]
    pub fn active(&self) -> Option<Arc<dyn KernelAdapter>> {
        self.active.as_ref().and_then(|id| self.get(id))
    }

    #[must_use]
    pub fn active_id(&self) -> Option<KernelId> {
        self.active.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ah_ports::KernelAdapter;
    use std::path::PathBuf;

    struct FakeKernel(KernelId);

    impl KernelAdapter for FakeKernel {
        fn id(&self) -> KernelId {
            self.0.clone()
        }
        fn display_name(&self) -> &'static str {
            "fake"
        }
        fn detect(&self) -> ah_domain::KernelDetection {
            ah_domain::KernelDetection::not_installed(self.0.clone())
        }
        fn config_paths(&self) -> Vec<PathBuf> {
            Vec::new()
        }
        fn start_session(
            &self,
            _options: &ah_ports::SessionOptions,
        ) -> ah_domain::Result<Box<dyn ah_ports::KernelSession>> {
            Err(ah_domain::Error::UnknownKernel("fake: no sessions".into()))
        }
        fn activate_provider(
            &self,
            _profile: &ah_domain::ProviderProfile,
            _api_key: Option<&str>,
        ) -> ah_domain::Result<()> {
            Err(ah_domain::Error::UnknownKernel(
                "fake: no provider writes".into(),
            ))
        }
        fn session_env(
            &self,
            _profile: &ah_domain::ProviderProfile,
            _api_key: &str,
        ) -> Vec<(String, String)> {
            Vec::new()
        }
        fn read_providers(&self) -> ah_domain::Result<Vec<ah_domain::ProviderProfile>> {
            Ok(Vec::new())
        }
        fn activate_native_provider(
            &self,
            _provider_key: &str,
            _model: &str,
        ) -> ah_domain::Result<()> {
            Err(ah_domain::Error::UnknownKernel(
                "fake: no native activation".into(),
            ))
        }
        fn list_sessions(
            &self,
            _cwd: &std::path::Path,
        ) -> ah_domain::Result<Vec<ah_domain::SessionSummary>> {
            Ok(Vec::new())
        }
    }

    #[test]
    fn register_rejects_duplicates() {
        let mut reg = KernelRegistry::new();
        reg.register(FakeKernel(KernelId::new("pi")))
            .expect("first ok");
        assert!(matches!(
            reg.register(FakeKernel(KernelId::new("pi"))),
            Err(RegistryError::DuplicateKernel(_))
        ));
    }

    #[test]
    fn set_active_requires_registered_kernel() {
        let mut reg = KernelRegistry::new();
        reg.register(FakeKernel(KernelId::new("pi"))).expect("ok");
        assert!(reg.set_active(&KernelId::new("codex")).is_err());
        reg.set_active(&KernelId::new("pi")).expect("ok");
        assert_eq!(reg.active().map(|a| a.id().0), Some("pi".to_string()));
    }
}
