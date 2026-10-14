use crate::{
    InvocationRequest,
    errors::INVALID_REQUEST as INVALID_CODE,
    foreign_languages::{ToolchainConfig, adapter_for},
};
use runinator_models::{runs::ProviderExecutionRequest, types::RuninatorType, value::Value};
use runinator_platform::{cancellation_token::CancellationToken, errors::SendableError};
use std::collections::BTreeMap;

mod inline_package;
use inline_package::InlinePackage;
mod code_request;
use code_request::CodeRequest;
mod code_runtime;
use code_runtime::CodeRuntime;
mod runtime_limits;
use runtime_limits::RuntimeLimits;

const LANGUAGE_KEY: &str = "language";
const SOURCE_KEY: &str = "source";
const CONTEXT_KEY: &str = "context";
const RUNTIME_KEY: &str = "runtime";
const EXPECTED_OUTPUT_TYPE_KEY: &str = "expected_output_type";

/// immutable inline source retained throughout shared preparation and invocation.
pub struct InlineInvocation {
    pub request: InvocationRequest,
    expected_output_type: Option<RuninatorType>,
    _source: InlinePackage,
}

impl InlineInvocation {
    pub fn normalize(
        mut invocation: InvocationRequest,
        token: &CancellationToken,
    ) -> Result<Self, SendableError> {
        let mut host: ProviderExecutionRequest = invocation
            .context
            .get("request")
            .ok_or_else(|| INVALID_CODE.error("inline invocation requires an execution context"))?
            .decode()
            .map_err(|error| INVALID_CODE.error(error.to_string()))?;
        host.parameters = invocation.input.clone();
        if let Some(input) = host.parameters.as_object_mut() {
            input
                .entry(String::from("runtime"))
                .or_insert_with(|| runinator_models::json!({}));
        }
        let code = parse_request(&host)?;
        let language = adapter_for(&code.language)?;
        let source = InlinePackage::stage(
            &invocation.package_path,
            language,
            &code.source,
            invocation.timeout_secs,
            token,
        )?;
        let mut runtime = runinator_models::packages::PackageRuntimeSpec::new(language.canonical());
        runtime.execution = code.runtime.execution;
        runtime.image = code.runtime.image;
        runtime.prepare = code.runtime.prepare;
        if runtime.execution == runinator_models::packages::PackageExecutionMode::Host
            && let Some(managed) =
                runinator_models::foreign_language_runtime::ForeignLanguageRuntime::for_language(
                    language.canonical(),
                )
        {
            runtime
                .prepare
                .retain(|command| !managed.prepare.contains(command));
        }
        let settings = crate::ForeignInvocation {
            protocol: 1,
            toolchain: ToolchainConfig {
                executable: code
                    .runtime
                    .executable
                    .unwrap_or_else(|| language.default_executable().into()),
                build_args: code.runtime.build_args,
                run_args: code.runtime.run_args,
            },
            environment: code.runtime.environment,
            max_output_bytes: code.runtime.limits.max_output_bytes,
        };
        invocation
            .context
            .as_object_mut()
            .ok_or_else(|| INVALID_CODE.error("invocation context must be an object"))?
            .insert("foreign_code".into(), Value::encode(&settings)?);
        invocation.package_path = source.directory.clone();
        invocation.handler = language.source_filename().into();
        invocation.runtime = runtime;
        invocation.limits = runinator_models::packages::PackageResourceLimits {
            timeout_seconds: invocation.timeout_secs.max(1),
            memory_mb: code.runtime.limits.memory_mb,
            cpu_millis: code.runtime.limits.cpu_millis,
            pids: code.runtime.limits.pids,
            tmp_mb: code.runtime.limits.tmpfs_mb,
            network: code.runtime.network,
        };
        invocation.input = code.context;
        Ok(Self {
            request: invocation,
            expected_output_type: code.expected_output_type,
            _source: source,
        })
    }
    pub fn validate_output(&self, value: &Value) -> Result<(), SendableError> {
        validate_code_output(value, self.expected_output_type.as_ref())
    }
}

pub fn validate_code_output(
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
    let execution = runtime
        .get("execution")
        .map(|value| value.decode::<runinator_models::packages::PackageExecutionMode>())
        .transpose()
        .map_err(|error| INVALID_CODE.error(format!("invalid runtime.execution: {error}")))?
        .unwrap_or_default();
    let image = runtime
        .get("image")
        .filter(|value| !value.is_null())
        .map(|value| non_empty_string(Some(value), "runtime.image"))
        .transpose()?;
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
        execution,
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

#[cfg(test)]
#[path = "inline_invocation_tests.rs"]
mod tests;
