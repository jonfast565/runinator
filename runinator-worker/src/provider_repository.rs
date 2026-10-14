use std::sync::Arc;

use runinator_models::workflows::WorkflowAction;
use runinator_platform::errors::SendableError;
use runinator_provider_catalog::StaticProvider;

// builds the provider set a worker resolves against. invoked fresh per resolution so each provider
// instance is owned by the action that executes it. production resolves only PackagesProvider;
// embedding tests can supply their own set.
pub type ProviderFactory = Arc<dyn Fn() -> Vec<StaticProvider> + Send + Sync>;

/// The production execution facade for all bound package actions.
pub fn default_provider_factory() -> ProviderFactory {
    Arc::new(|| {
        vec![Box::new(
            runinator_provider_packages::PackagesProvider::with_runtime(container_runtime()),
        )]
    })
}

pub fn resolve_provider(
    providers: &ProviderFactory,
    action: &WorkflowAction,
) -> Result<StaticProvider, SendableError> {
    if let Some(provider) = providers()
        .into_iter()
        .find(|p| p.name() == action.provider)
    {
        return Ok(provider);
    }

    tracing::warn!(
        provider = %action.provider,
        "provider not found in the configured provider factory"
    );
    Err(crate::errors::PROVIDER_NOT_FOUND.error(&action.provider))
}

#[cfg(test)]
mod test_provider;

#[cfg(test)]
#[path = "provider_repository_tests.rs"]
mod tests;

fn container_runtime() -> Arc<dyn runinator_package_runtime::InvocationRuntime> {
    let backend = runinator_platform::env::non_empty("RUNINATOR_CONTAINER_BACKEND")
        .unwrap_or_else(|| "docker".into());
    match backend.as_str() {
        "docker" => Arc::new(runinator_package_runtime::PackageInvocationRuntime),
        #[cfg(feature = "kubernetes")]
        "kubernetes" => {
            match runinator_executor_kubernetes::KubernetesExecutorConfig::from_environment() {
                Ok(config) => {
                    Arc::new(runinator_executor_kubernetes::KubernetesInvocationRuntime { config })
                }
                Err(error) => Arc::new(UnavailableInvocationRuntime(
                    "kubernetes",
                    error.to_string(),
                )),
            }
        }
        _ => Arc::new(UnavailableInvocationRuntime(
            "unavailable",
            format!("container backend '{backend}' is unavailable in this worker build"),
        )),
    }
}
mod unavailable_invocation_runtime;
use unavailable_invocation_runtime::UnavailableInvocationRuntime;
