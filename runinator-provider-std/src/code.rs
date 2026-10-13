use runinator_platform::cancellation_token::CancellationToken;
use std::{collections::BTreeMap, sync::Arc};

use runinator_models::runs::ProviderExecutionEvent;
use runinator_models::runs::ProviderExecutionRequest;
use runinator_models::runs::TaskExecutionResult;
use runinator_models::types::RuninatorType;
use runinator_models::value::Value;
use runinator_platform::errors::SendableError;
use runinator_plugin::provider::ProviderEventSink;
use runinator_sandbox::{LineSink, Stream};

use crate::errors::INVALID_CODE;
use crate::foreign_languages::{ToolchainConfig, adapter_for};

pub(crate) fn execute_code(
    request: &ProviderExecutionRequest,
    sink: Option<Arc<dyn ProviderEventSink>>,
    token: CancellationToken,
) -> Result<TaskExecutionResult, SendableError> {
    let code = parse_request(request)?;
    let language = adapter_for(&code.language)?;
    let package = InlinePackage::stage(language, &code.source, request.timeout_secs, &token)?;
    let mut runtime = runinator_models::packages::PackageRuntimeSpec::new(&code.language);
    runtime.image = Some(code.runtime.image.clone());
    runtime.prepare = code.runtime.prepare;
    let settings = runinator_package_runtime::ForeignInvocation {
        protocol: 1,
        toolchain: ToolchainConfig {
            executable: code
                .runtime
                .executable
                .unwrap_or_else(|| language.default_executable().to_string()),
            build_args: code.runtime.build_args,
            run_args: code.runtime.run_args,
        },
        environment: code.runtime.environment,
        max_output_bytes: code.runtime.limits.max_output_bytes,
    };
    let invoke = runinator_package_runtime::InvocationRequest {
        package_path: package.directory.clone(),
        handler: language.source_filename().into(),
        runtime,
        limits: runinator_models::packages::PackageResourceLimits {
            timeout_seconds: request.timeout_secs.max(1),
            memory_mb: code.runtime.limits.memory_mb,
            cpu_millis: code.runtime.limits.cpu_millis,
            pids: code.runtime.limits.pids,
            tmp_mb: code.runtime.limits.tmpfs_mb,
            network: code.runtime.network,
        },
        input: code.context,
        context: runinator_models::json!({"foreign_code":settings,"request":request}),
        timeout_secs: request.timeout_secs,
    };
    let logs = sink.map(|sink| Arc::new(EventLineSink(sink)) as Arc<dyn LineSink>);
    let output = runinator_package_runtime::InvocationRuntime::invoke(
        &runinator_package_runtime::PackageInvocationRuntime,
        &invoke,
        logs,
        token,
    )?;
    let output_json = output.output;
    validate_code_output(&output_json, code.expected_output_type.as_ref())?;

    Ok(TaskExecutionResult {
        message: Some(format!(
            "{} code completed in docker image {}",
            language.canonical(),
            code.runtime.image
        )),
        output_json: Some(output_json),
        chunks: Vec::new(),
        artifacts: Vec::new(),
    })
}

#[cfg(test)]
pub(crate) use runinator_package_runtime::read_output_value as parse_code_output;

pub(crate) fn validate_code_output(
    output: &Value,
    expected: Option<&RuninatorType>,
) -> Result<(), SendableError> {
    let Some(expected) = expected else {
        return Ok(());
    };
    expected.validate_value(output).map_err(|violation| {
        INVALID_CODE.error(violation.message_with_label("foreign compute result"))
    })
}

fn parse_request(request: &ProviderExecutionRequest) -> Result<CodeRequest, SendableError> {
    let language = string_param(request, LANGUAGE_KEY)?;
    let source = string_param(request, SOURCE_KEY)?;
    let runtime = runtime_param(request)?;
    let context = request
        .parameters
        .get(CONTEXT_KEY)
        .cloned()
        .unwrap_or(Value::Null);
    let expected_output_type = request
        .parameters
        .get(EXPECTED_OUTPUT_TYPE_KEY)
        .map(|value| value.decode::<RuninatorType>())
        .transpose()
        .map_err(|err| INVALID_CODE.error(format!("invalid expected output type: {err}")))?;
    Ok(CodeRequest {
        language,
        source,
        runtime,
        context,
        expected_output_type,
    })
}

fn string_param(request: &ProviderExecutionRequest, name: &str) -> Result<String, SendableError> {
    request
        .parameters
        .get(name)
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| INVALID_CODE.error(format!("missing string parameter '{name}'")))
}

fn runtime_param(request: &ProviderExecutionRequest) -> Result<CodeRuntime, SendableError> {
    let runtime = request
        .parameters
        .get(RUNTIME_KEY)
        .and_then(Value::as_object)
        .ok_or_else(|| INVALID_CODE.error("missing runtime config"))?;
    let image = non_empty_string(runtime.get("image"), "runtime.image")?;
    let prepare = runtime
        .get("prepare")
        .map(|value| value.decode::<Vec<Vec<String>>>())
        .transpose()
        .map_err(|error| INVALID_CODE.error(format!("invalid runtime.prepare: {error}")))?
        .unwrap_or_default();
    let network = runtime
        .get("network")
        .map(|value| {
            value
                .as_bool()
                .ok_or_else(|| INVALID_CODE.error("runtime.network must be a boolean"))
        })
        .transpose()?
        .unwrap_or(true);
    let environment = parse_environment(runtime.get("environment"))?;
    let toolchain = optional_object(runtime.get("toolchain"), "runtime.toolchain")?;
    let executable = optional_executable(toolchain)?;
    let build_args = parse_string_array(
        toolchain.and_then(|value| value.get("build_args")),
        "runtime.toolchain.build_args",
    )?;
    let run_args = parse_string_array(
        toolchain.and_then(|value| value.get("run_args")),
        "runtime.toolchain.run_args",
    )?;
    let limits = RuntimeLimits::parse(runtime.get("limits"))?;
    Ok(CodeRuntime {
        image,
        prepare,
        network,
        environment,
        executable,
        build_args,
        run_args,
        limits,
    })
}

fn non_empty_string(value: Option<&Value>, field: &str) -> Result<String, SendableError> {
    value
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .ok_or_else(|| INVALID_CODE.error(format!("{field} must be a non-empty string")))
}

fn optional_executable(
    toolchain: Option<&runinator_models::value::Map>,
) -> Result<Option<String>, SendableError> {
    let Some(value) = toolchain.and_then(|value| value.get("executable")) else {
        return Ok(None);
    };
    non_empty_string(Some(value), "runtime.toolchain.executable").map(Some)
}

fn optional_object<'a>(
    value: Option<&'a Value>,
    field: &str,
) -> Result<Option<&'a runinator_models::value::Map>, SendableError> {
    let Some(value) = value else {
        return Ok(None);
    };
    value
        .as_object()
        .map(Some)
        .ok_or_else(|| INVALID_CODE.error(format!("{field} must be an object")))
}

fn parse_environment(value: Option<&Value>) -> Result<BTreeMap<String, String>, SendableError> {
    let Some(environment) = optional_object(value, "runtime.environment")? else {
        return Ok(BTreeMap::new());
    };
    let mut parsed = BTreeMap::new();
    for (name, value) in environment {
        if !runinator_platform::validation::is_portable_environment_name(name) {
            return Err(INVALID_CODE.error(format!(
                "runtime.environment contains invalid variable name '{name}'"
            )));
        }
        if name.starts_with("RUNINATOR_") {
            return Err(INVALID_CODE.error(format!(
                "runtime.environment cannot override reserved variable '{name}'"
            )));
        }
        let value = value.as_str().ok_or_else(|| {
            INVALID_CODE.error(format!("runtime.environment.{name} must be a string"))
        })?;
        parsed.insert(name.clone(), value.to_string());
    }
    Ok(parsed)
}

fn parse_string_array(value: Option<&Value>, field: &str) -> Result<Vec<String>, SendableError> {
    let Some(value) = value else {
        return Ok(Vec::new());
    };
    let values = value
        .as_array()
        .ok_or_else(|| INVALID_CODE.error(format!("{field} must be an array of strings")))?;
    values
        .iter()
        .map(|value| {
            value
                .as_str()
                .map(str::to_string)
                .ok_or_else(|| INVALID_CODE.error(format!("{field} must contain only strings")))
        })
        .collect()
}

mod inline_package;
use inline_package::InlinePackage;

mod code_request;
use code_request::CodeRequest;

mod code_runtime;
use code_runtime::CodeRuntime;

mod runtime_limits;
use runtime_limits::RuntimeLimits;

mod event_line_sink;
use event_line_sink::EventLineSink;

#[cfg(test)]
#[path = "code_tests.rs"]
mod tests;

#[allow(unused_imports)]
pub(crate) use runinator_provider_metadata::std::{
    CONTEXT_KEY, EXPECTED_OUTPUT_TYPE_KEY, LANGUAGE_KEY, RUNTIME_KEY, SOURCE_KEY,
};
