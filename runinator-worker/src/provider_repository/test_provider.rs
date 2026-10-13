use std::sync::Arc;

use runinator_models::providers::{ActionMetadata, ProviderMetadata};
use runinator_models::runs::{ProviderExecutionRequest, TaskExecutionResult};
use runinator_platform::cancellation_token::CancellationToken;
use runinator_platform::errors::SendableError;
use runinator_plugin::provider::{Provider, ProviderEventSink};

pub(super) struct TestProvider;

impl Provider for TestProvider {
    fn name(&self) -> String {
        "fixture".into()
    }

    fn metadata(&self) -> ProviderMetadata {
        ProviderMetadata {
            name: self.name(),
            actions: vec![ActionMetadata::new("call", "echo the test input")],
            metadata: Default::default(),
        }
    }

    fn execute_service(
        &self,
        request: ProviderExecutionRequest,
        _sink: Option<Arc<dyn ProviderEventSink>>,
        _token: CancellationToken,
    ) -> Result<TaskExecutionResult, SendableError> {
        Ok(TaskExecutionResult {
            message: None,
            output_json: Some(request.parameters),
            chunks: vec![],
            artifacts: vec![],
        })
    }
}
