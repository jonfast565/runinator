#[allow(unused_imports)]
use super::*;

#[derive(Clone)]
pub struct SlackProvider;

impl Provider for SlackProvider {
    fn name(&self) -> String {
        "slack".into()
    }

    fn metadata(&self) -> ProviderMetadata {
        runinator_provider_metadata::slack::metadata()
    }

    fn execute_service(
        &self,
        request: ProviderExecutionRequest,
        _sink: Option<Arc<dyn ProviderEventSink>>,
        _token: runinator_platform::cancellation_token::CancellationToken,
    ) -> Result<TaskExecutionResult, SendableError> {
        let function = request.action_function.as_str();
        if matches!(function, "send" | "send_message") {
            return send_message(request);
        }
        let Some(action) = read::find_action(function) else {
            return Err(UNSUPPORTED_ACTION.error(function));
        };
        read::execute_read(action, &request)
    }
}
