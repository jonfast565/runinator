//! pluggable node provisioning: a `Provisioner` trait with supervisor (local process) and
//! kubernetes (deployment scale) backends, plus a registry that WS/ctl drive over the API.

#[cfg(any(feature = "backends", test))]
mod labels;

pub mod errors;
#[cfg(feature = "backends")]
pub mod factory;
#[cfg(feature = "kubernetes")]
pub mod kubernetes;
#[cfg(feature = "backends")]
pub mod supervisor;
pub mod traits;

#[cfg(feature = "backends")]
pub use factory::{
    build_registry, KubernetesBackendConfig, ProvisionerConfig, SupervisorBackendConfig,
};
#[cfg(feature = "backends")]
pub use supervisor::{SupervisorNodeTemplate, SupervisorProvisioner};
pub use traits::{Provisioner, ProvisionerRegistry};
