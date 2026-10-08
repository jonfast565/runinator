use runinator_provider_support::process_runner::{NativeProcessRunner, ProcessRunner};
use std::sync::Arc;

use runinator_models::json;
use runinator_models::providers::ActionAuthenticationAlternative;
use runinator_models::providers::ActionAuthenticationMetadata;
use runinator_models::providers::ActionMetadata;
use runinator_models::providers::CredentialInjection;
use runinator_models::providers::ExecutionProfileSupport;
use runinator_models::providers::ParameterMetadata;
use runinator_models::providers::ProviderMetadata;
use runinator_models::providers::ProviderRuntimeMetadata;
use runinator_models::providers::ResultMetadata;
use runinator_models::providers::RuninatorType;
use runinator_models::runs::ProviderExecutionRequest;
use runinator_models::runs::TaskExecutionResult;
use runinator_platform::errors::SendableError;
use runinator_plugin::provider::{Provider, ProviderEventSink};

use crate::claude_code::run_claude_code;
use crate::codex::run_codex;
use crate::copilot::run_copilot;
use crate::errors::INVALID_PARAMS;
use crate::params::{
    default_binary, default_codex_binary, default_codex_sandbox, default_copilot_binary,
    default_effort, default_model, default_output_format,
};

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
        ProviderMetadata {
            name: self.name(),
            actions: vec![
                ActionMetadata::new("execute", "Run an AI command via shell")
                    .with_parameters(vec![
                        ParameterMetadata::required("command", RuninatorType::String),
                        ParameterMetadata::optional("input", RuninatorType::Any),
                    ])
                    .with_results(vec![ResultMetadata::new("response", RuninatorType::Any)]),
                ActionMetadata::new(
                    "claude_code",
                    "Invoke Claude Code as a one-shot command, interactive terminal, or steerable JSONL harness session",
                )
                .with_parameters(vec![
                    ParameterMetadata::required("prompt", RuninatorType::String),
                    ParameterMetadata::optional("prompt_asset", RuninatorType::String),
                    // the authoring idiom passes a nullable config slot straight through
                    // (`prompt_override: prompt_settings.config.review`), so an explicit null has
                    // to type-check as "no override" rather than fail pack validation.
                    ParameterMetadata::optional(
                        "prompt_override",
                        RuninatorType::Union(vec![RuninatorType::String, RuninatorType::Null]),
                    ),
                    ParameterMetadata::optional("prompt_context", RuninatorType::String),
                    ParameterMetadata::optional("interactive", RuninatorType::Boolean)
                        .with_default(json!(false)),
                    ParameterMetadata::optional("model", RuninatorType::String)
                        .with_default(json!(default_model())),
                    ParameterMetadata::optional("effort", RuninatorType::String)
                        .with_default(json!(default_effort())),
                    ParameterMetadata::optional("binary", RuninatorType::String)
                        .with_default(json!(default_binary())),
                    ParameterMetadata::optional("working_dir", RuninatorType::String),
                    ParameterMetadata::optional("allowed_tools", RuninatorType::String),
                    ParameterMetadata::optional("output_format", RuninatorType::String)
                        .with_default(json!(default_output_format())),
                    ParameterMetadata::optional("permission_mode", RuninatorType::String),
                    ParameterMetadata::optional("harnessed", RuninatorType::Boolean)
                        .with_default(json!(false)),
                    ParameterMetadata::optional("role", RuninatorType::String),
                    ParameterMetadata::optional("resume_session", RuninatorType::String),
                    ParameterMetadata::optional("mcp_config", RuninatorType::String),
                    ParameterMetadata::optional("mission_mcp", RuninatorType::Boolean)
                        .with_default(json!(false)),
                    ParameterMetadata::optional("mission_id", RuninatorType::String),
                    ParameterMetadata::optional("max_turns", RuninatorType::Integer),
                    ParameterMetadata::optional("output_schema", RuninatorType::Any),
                    ParameterMetadata::optional(
                        "extra_args",
                        RuninatorType::array(RuninatorType::String),
                    ),
                    ParameterMetadata::optional("env", RuninatorType::map(RuninatorType::String)),
                ])
                .with_results(vec![
                    ResultMetadata::new("response", RuninatorType::Any),
                    ResultMetadata::new("prompt", RuninatorType::Any),
                ])
                .as_agent("prompt", "/response/result")
                .with_authentication(ActionAuthenticationMetadata::optional(vec![
                    ActionAuthenticationAlternative::ExecutionProfile,
                ]))
                .with_credential_scopes(["claude"]),
                ActionMetadata::new(
                    "codex",
                    "Invoke Codex CLI as a one-shot command or steerable app-server session",
                )
                .with_parameters(vec![
                    ParameterMetadata::required("prompt", RuninatorType::String),
                    ParameterMetadata::optional("api_key", RuninatorType::String)
                        .secret()
                        .inject(CredentialInjection::Environment {
                            name: "CODEX_API_KEY".into(),
                            template: "${secret}".into(),
                        }),
                    ParameterMetadata::optional("binary", RuninatorType::String)
                        .with_default(json!(default_codex_binary())),
                    ParameterMetadata::optional("model", RuninatorType::String),
                    ParameterMetadata::optional("reasoning_effort", RuninatorType::String),
                    ParameterMetadata::optional("working_dir", RuninatorType::String),
                    ParameterMetadata::optional("harnessed", RuninatorType::Boolean)
                        .with_default(json!(false)),
                    ParameterMetadata::optional("role", RuninatorType::String),
                    ParameterMetadata::optional("resume_thread", RuninatorType::String),
                    ParameterMetadata::optional("session_slot", RuninatorType::String),
                    ParameterMetadata::optional("mission_mcp", RuninatorType::Boolean)
                        .with_default(json!(false)),
                    ParameterMetadata::optional("mission_id", RuninatorType::String),
                    ParameterMetadata::optional("sandbox", RuninatorType::String)
                        .with_default(json!(default_codex_sandbox())),
                    ParameterMetadata::optional("output_schema", RuninatorType::Any),
                    ParameterMetadata::optional(
                        "extra_args",
                        RuninatorType::array(RuninatorType::String),
                    ),
                ])
                .with_results(vec![ResultMetadata::new("response", RuninatorType::Any)])
                .as_agent("prompt", "/response/result")
                .with_authentication(ActionAuthenticationMetadata::required(vec![
                    ActionAuthenticationAlternative::secrets(["api_key"]),
                    ActionAuthenticationAlternative::ExecutionProfile,
                ])
                .allow_multiple())
                .with_credential_scopes(["codex"]),
                ActionMetadata::new(
                    "copilot",
                    "Invoke GitHub Copilot CLI as a one-shot command or steerable ACP session",
                )
                .with_parameters(vec![
                    ParameterMetadata::required("prompt", RuninatorType::String),
                    ParameterMetadata::optional("token", RuninatorType::String)
                        .secret()
                        .inject(CredentialInjection::Environment {
                            name: "COPILOT_GITHUB_TOKEN".into(),
                            template: "${secret}".into(),
                        }),
                    ParameterMetadata::optional("binary", RuninatorType::String)
                        .with_default(json!(default_copilot_binary())),
                    ParameterMetadata::optional("model", RuninatorType::String),
                    ParameterMetadata::optional("reasoning_effort", RuninatorType::String),
                    ParameterMetadata::optional("working_dir", RuninatorType::String),
                    ParameterMetadata::optional("harnessed", RuninatorType::Boolean)
                        .with_default(json!(false)),
                    ParameterMetadata::optional("role", RuninatorType::String),
                    ParameterMetadata::optional("resume_session", RuninatorType::String),
                    ParameterMetadata::optional("session_slot", RuninatorType::String),
                    ParameterMetadata::optional("mission_mcp", RuninatorType::Boolean)
                        .with_default(json!(false)),
                    ParameterMetadata::optional("mission_id", RuninatorType::String),
                    ParameterMetadata::optional(
                        "allow_tools",
                        RuninatorType::array(RuninatorType::String),
                    ),
                    ParameterMetadata::optional(
                        "allow_urls",
                        RuninatorType::array(RuninatorType::String),
                    ),
                    ParameterMetadata::optional(
                        "available_tools",
                        RuninatorType::array(RuninatorType::String),
                    ),
                ])
                .with_results(vec![ResultMetadata::new("response", RuninatorType::Any)])
                .as_agent("prompt", "/response/result")
                .with_authentication(ActionAuthenticationMetadata::required(vec![
                    ActionAuthenticationAlternative::secrets(["token"]),
                    ActionAuthenticationAlternative::ExecutionProfile,
                    ActionAuthenticationAlternative::LocalMachine,
                ])
                .allow_multiple())
                .with_credential_scopes(["copilot"]),
            ],
            metadata: ProviderRuntimeMetadata {
                credential_scopes: vec!["claude".into(), "codex".into(), "copilot".into()],
                contract: Some("stdin/stdout JSON".into()),
                execution_profile: ExecutionProfileSupport::Subprocess,
            },
        }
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
