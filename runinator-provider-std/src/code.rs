use runinator_models::{
    packages::{PackageExecutionPolicy, PackageRuntimeSpec},
    runs::{ProviderExecutionEvent, ProviderExecutionRequest, TaskExecutionResult},
};
use runinator_package_runtime::{
    InlineInvocation, InvocationRequest, InvocationRuntime, PackageInvocationRuntime,
};
use runinator_platform::{cancellation_token::CancellationToken, errors::SendableError};
use runinator_plugin::provider::ProviderEventSink;
use runinator_sandbox::{LineSink, Stream};
use std::sync::Arc;

pub(crate) fn execute_code(
    request: &ProviderExecutionRequest,
    sink: Option<Arc<dyn ProviderEventSink>>,
    token: CancellationToken,
) -> Result<TaskExecutionResult, SendableError> {
    if request.parameters.get("language").is_some() && request.parameters.get("runtime").is_none() {
        return Err(
            runinator_package_runtime::errors::INVALID_REQUEST.error("missing runtime config")
        );
    }
    let directory = std::env::temp_dir().join("runinator-inline");
    std::fs::create_dir_all(&directory)?;
    let inline = InlineInvocation::normalize(
        InvocationRequest {
            execution_policy: PackageExecutionPolicy::ContainerOnly,
            package_path: directory,
            handler: "std.code".into(),
            runtime: PackageRuntimeSpec::new("rust"),
            limits: Default::default(),
            input: request.parameters.clone(),
            context: runinator_models::json!({"request":request}),
            timeout_secs: request.timeout_secs,
        },
        &token,
    )?;
    let logs = sink.map(|sink| Arc::new(EventLineSink(sink)) as Arc<dyn LineSink>);
    let outcome = PackageInvocationRuntime.invoke(&inline.request, logs, token)?;
    inline.validate_output(&outcome.output)?;
    Ok(TaskExecutionResult {
        message: Some("foreign code completed".into()),
        output_json: Some(outcome.output),
        chunks: Vec::new(),
        artifacts: Vec::new(),
    })
}

#[cfg(test)]
pub(crate) use runinator_package_runtime::{
    read_output_value as parse_code_output, validate_code_output,
};

mod event_line_sink;
use event_line_sink::EventLineSink;
