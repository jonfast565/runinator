use std::sync::Arc;

use runinator_models::providers::ProviderMetadata;
use runinator_models::runs::ProviderExecutionRequest;
use runinator_models::runs::TaskExecutionResult;
use runinator_platform::cancellation_token::CancellationToken;
use runinator_platform::errors::SendableError;
use runinator_plugin::provider::{Provider, ProviderEventSink};

use crate::runner::execute;

/// reads, writes, and inspects files on the machine the worker runs on, confined to a configured
/// sandbox root. intended for an embedded desktop worker; it is deliberately kept out of the shared
/// server catalog so cloud workers never touch a user's disk. every result carries
/// `location: "local"` to distinguish on-disk files from cloud-stored artifacts.
#[derive(Clone)]
pub struct LocalProvider;

impl Provider for LocalProvider {
    fn name(&self) -> String {
        "local".to_string()
    }

    fn metadata(&self) -> ProviderMetadata {
        runinator_provider_metadata::local_files::metadata()
    }

    fn execute_service(
        &self,
        request: ProviderExecutionRequest,
        _sink: Option<Arc<dyn ProviderEventSink>>,
        _token: CancellationToken,
    ) -> Result<TaskExecutionResult, SendableError> {
        execute(&request)
    }
}
