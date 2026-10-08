#[allow(unused_imports)]
use super::*;

#[derive(Clone)]
pub struct GitHubCliProvider<R = NativeProcessRunner> {
    pub(super) runner: R,
}

impl<R: ProcessRunner> GitHubCliProvider<R> {
    pub fn with_runner(runner: R) -> Self {
        Self { runner }
    }
}

impl<R: ProcessRunner + Clone + 'static> Provider for GitHubCliProvider<R> {
    fn name(&self) -> String {
        "github_cli".into()
    }

    fn metadata(&self) -> ProviderMetadata {
        ProviderMetadata {
            name: self.name(),
            actions: vec![
                ActionMetadata::new("api", "Call a GitHub REST endpoint through gh")
                    .with_parameters(vec![
                        ParameterMetadata::required("endpoint", RuninatorType::String),
                        ParameterMetadata::optional("method", RuninatorType::String)
                            .with_default(json!("GET")),
                        ParameterMetadata::optional("body", RuninatorType::Any),
                        ParameterMetadata::optional(
                            "headers",
                            RuninatorType::map(RuninatorType::String),
                        ),
                        ParameterMetadata::optional("hostname", RuninatorType::String),
                        ParameterMetadata::optional("paginate", RuninatorType::Boolean)
                            .with_default(json!(false)),
                    ])
                    .with_results(vec![ResultMetadata::new("response", RuninatorType::Any)])
                    .with_delivery_semantics(DeliverySemantics::AtLeastOnce),
                ActionMetadata::new("graphql", "Call the GitHub GraphQL API through gh")
                    .with_parameters(vec![
                        ParameterMetadata::required("query", RuninatorType::String),
                        ParameterMetadata::optional(
                            "variables",
                            RuninatorType::map(RuninatorType::Any),
                        ),
                        ParameterMetadata::optional("hostname", RuninatorType::String),
                    ])
                    .with_results(vec![ResultMetadata::new("response", RuninatorType::Any)])
                    .with_delivery_semantics(DeliverySemantics::AtLeastOnce),
                ActionMetadata::new("run", "Run an allowlisted GitHub CLI command")
                    .with_parameters(vec![ParameterMetadata::required(
                        "args",
                        RuninatorType::array(RuninatorType::String),
                    )])
                    .with_results(vec![
                        ResultMetadata::new("stdout", RuninatorType::String),
                        ResultMetadata::new("stderr", RuninatorType::String),
                    ]),
            ]
            .into_iter()
            .map(with_github_cli_authentication)
            .collect(),
            metadata: ProviderRuntimeMetadata {
                credential_scopes: vec!["github".into()],
                contract: None,
                execution_profile: ExecutionProfileSupport::Subprocess,
            },
        }
    }

    fn execute_service(
        &self,
        request: ProviderExecutionRequest,
        _sink: Option<Arc<dyn ProviderEventSink>>,
        token: CancellationToken,
    ) -> Result<TaskExecutionResult, SendableError> {
        let (args, stdin) = action_command::action_command(&request)?;

        let mut command = Command::new("gh");
        command
            .args(&args)
            .env_remove("GH_TOKEN")
            .env_remove("GITHUB_TOKEN")
            .env("GH_PROMPT_DISABLED", "1")
            .env("GH_PAGER", "cat")
            .env("NO_COLOR", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        apply_workspace_dir(&mut command, request.workspace_path.as_deref())?;
        apply_execution_profile(&mut command, request.execution_profile.as_ref());
        runinator_provider_support::apply_command_credentials(&mut command, &request);
        let timeout = Duration::from_secs(request.timeout_secs.max(1) as u64);
        let result = self
            .runner
            .run(ProcessRequest {
                command: &mut command,
                input: stdin,
                timeout,
                cancellation: &token,
                sink: None,
            })
            .map_err(|error| process_failure(error, timeout))?;
        let status = result.status;
        let output = result.output;
        if output.stdout.len().saturating_add(output.stderr.len()) > MAX_OUTPUT_BYTES {
            return Err(
                errors::OUTPUT_TOO_LARGE.error(format!("maximum is {MAX_OUTPUT_BYTES} bytes"))
            );
        }
        if !status.success() {
            return Err(errors::COMMAND_FAILED.error(sanitize_stderr(&output.stderr)));
        }
        let result = if request.action_function == "run" {
            json!({ "stdout": output.stdout, "stderr": output.stderr })
        } else if output.stdout.trim().is_empty() {
            json!({ "response": null })
        } else {
            let value: Value = serde_json::from_str(&output.stdout)
                .map_err(|error| errors::INVALID_JSON.error(error))?;
            json!({ "response": value })
        };
        Ok(TaskExecutionResult {
            message: Some(format!("github cli {} completed", request.action_function)),
            output_json: Some(result),
            chunks: Vec::new(),
            artifacts: Vec::new(),
        })
    }
}
