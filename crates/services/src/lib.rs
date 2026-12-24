//! Application layer: use cases orchestrating ports. No concrete adapter or
//! storage implementation is referenced here — only traits (ports).

pub mod kernel_registry;
pub mod kernel_service;
pub mod provider_service;

pub use kernel_registry::KernelRegistry;
pub use kernel_service::KernelService;
pub use provider_service::ProviderService;
