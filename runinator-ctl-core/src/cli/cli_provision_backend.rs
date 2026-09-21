use super::*;

/// CLI-facing provisioning backend, mapped to the shared `ProvisionBackend`.
#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum CliProvisionBackend {
    Standalone,
    Supervisor,
    Kubernetes,
}

impl From<CliProvisionBackend> for ProvisionBackend {
    fn from(backend: CliProvisionBackend) -> Self {
        match backend {
            CliProvisionBackend::Standalone => ProvisionBackend::Standalone,
            CliProvisionBackend::Supervisor => ProvisionBackend::Supervisor,
            CliProvisionBackend::Kubernetes => ProvisionBackend::Kubernetes,
        }
    }
}
