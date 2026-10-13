use std::sync::Arc;

use runinator_models::workflows::WorkflowAction;
use runinator_platform::errors::SendableError;
use runinator_provider_catalog::{StaticProvider, built_in_providers};

// builds the provider set a worker resolves against. invoked fresh per resolution so each provider
// instance is owned by the action that executes it. production resolves only PackagesProvider;
// embedding tests can supply their own set.
pub type ProviderFactory = Arc<dyn Fn() -> Vec<StaticProvider> + Send + Sync>;

/// The production execution facade for all bound package actions.
pub fn default_provider_factory() -> ProviderFactory {
    Arc::new(built_in_providers)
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
