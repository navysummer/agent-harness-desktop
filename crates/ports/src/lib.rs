//! Ports layer: traits only, no implementations.
//!
//! Implementations live in `ah-infra` (generic stores) and per-kernel adapter
//! crates (`ah-kernel-pi`, …). The application layer depends on these traits,
//! never on concrete implementations.

pub mod adapter;
pub mod store;

pub use adapter::KernelAdapter;
pub use store::{ConfigStore, SecretStore};
