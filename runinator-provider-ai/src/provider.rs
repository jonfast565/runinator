use runinator_platform::process_runner::{NativeProcessRunner, ProcessRunner};
use std::sync::Arc;

use runinator_models::providers::ProviderMetadata;
use runinator_models::runs::ProviderExecutionRequest;
use runinator_models::runs::TaskExecutionResult;
use runinator_platform::errors::SendableError;
use runinator_plugin::provider::{Provider, ProviderEventSink};

use crate::claude_code::run_claude_code;
use crate::codex::run_codex;
use crate::copilot::run_copilot;
use crate::errors::INVALID_PARAMS;

#[derive(Clone)]
pub struct AiCommandProvider<R = NativeProcessRunner> {
    runner: R,
}
#[allow(non_upper_case_globals)]
pub const AiCommandProvider: AiCommandProvider = AiCommandProvider {
    runner: NativeProcessRunner,
};
impl<R: ProcessRunner> AiCommandProvider<R> {
    pub fn with_runner(runner: R) -> Self {
        Self { runner }
    }
}

impl<R: ProcessRunner + Clone + 'static> Provider for AiCommandProvider<R> {
    fn name(&self) -> String {
        "ai-command".into()
    }

    fn metadata(&self) -> ProviderMetadata {
        runinator_provider_metadata::ai::metadata()
    }

    fn execute_service(
        &self,
        request: ProviderExecutionRequest,
        sink: Option<Arc<dyn ProviderEventSink>>,
        token: runinator_platform::cancellation_token::CancellationToken,
    ) -> Result<TaskExecutionResult, SendableError> {
        match request.action_function.as_str() {
            "claude_code" => run_claude_code(&request, sink, token, &self.runner),
            "codex" => run_codex(&request, sink, token, &self.runner),
            "copilot" => run_copilot(&request, sink, token, &self.runner),
            other => {
                Err(INVALID_PARAMS.error(format!("unsupported ai-command function '{other}'")))
            }
        }
    }
}
