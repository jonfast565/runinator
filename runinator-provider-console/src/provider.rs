use std::sync::Arc;

use runinator_models::providers::ProviderMetadata;
use runinator_models::runs::ProviderExecutionRequest;
use runinator_models::runs::TaskExecutionResult;
use runinator_platform::errors::SendableError;
use runinator_plugin::provider::{Provider, ProviderEventSink};

use crate::{
    errors::INVALID_PARAMS,
    runner::{execute_command, execute_input},
};

#[derive(Clone)]
pub struct ConsoleProvider;

impl Provider for ConsoleProvider {
    fn name(&self) -> String {
        "console".to_string()
    }

    fn metadata(&self) -> ProviderMetadata {
        runinator_provider_metadata::console::metadata()
    }

    fn execute_service(
        &self,
        request: ProviderExecutionRequest,
        sink: Option<Arc<dyn ProviderEventSink>>,
        token: runinator_platform::cancellation_token::CancellationToken,
    ) -> Result<TaskExecutionResult, SendableError> {
        match request.action_function.as_str() {
            "run" => execute_command(&request, sink, token),
            "input" => execute_input(&request, sink, token),
            other => Err(INVALID_PARAMS.error(format!("unsupported console function '{other}'"))),
        }
    }
}
