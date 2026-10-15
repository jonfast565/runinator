//! Shared preparation, invocation framing, and execution policy for code packages.

use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

use runinator_models::value::Value;
use runinator_platform::cancellation_token::CancellationToken;
use runinator_platform::errors::SendableError;
use runinator_sandbox::{LineSink, SandboxError, SandboxLimits};
mod invocation_directory;
use invocation_directory::InvocationDirectory;

use crate::errors::{
    INVALID_OUTPUT, INVOCATION_CANCELED, INVOCATION_FAILED, INVOCATION_TIMEOUT, PACKAGE_UNREADABLE,
    RUNTIME_UNAVAILABLE,
};
use crate::invocation_request::InvocationRequest;

/// where the package is mounted inside the container.
const PACKAGE_DIR: &str = "/package";
/// where the shim, the input, and the output live. writable; the package mount is not.
const RUNTIME_DIR: &str = "/runinator";
const INPUT_FILE: &str = "input.json";
const OUTPUT_FILE: &str = "output.json";
const CONTEXT_FILE: &str = "context.json";

/// the sandbox envelope an export's declared limits turn into.
///
/// the manifest supplies the numbers and the sandbox's hardened defaults supply everything the
/// manifest cannot name — no capabilities, no new privileges, an unprivileged uid — so a package
/// cannot opt out of the parts that are not its decision to make.
fn limits_for(request: &InvocationRequest) -> SandboxLimits {
    let declared = &request.limits;
    SandboxLimits {
        timeout: Duration::from_secs(request.effective_timeout_secs()),
        memory_mb: Some(declared.memory_mb.max(1)),
        cpu_millis: Some(declared.cpu_millis.max(1)),
        pids: Some(declared.pids.max(1)),
        network: declared.network,
        read_only_root: true,
        tmpfs_mb: Some(declared.tmp_mb.max(1)),
        ..SandboxLimits::default()
    }
}

pub fn stage_invocation_payload(
    runtime_dir: &Path,
    request: &InvocationRequest,
) -> Result<(), SendableError> {
    let payload = runinator_models::json!({
        "protocol": 1,
        "kind": "invoke",
        "input": request.input.clone(),
        "context": request.context.clone(),
    });
    let encoded = serde_json::to_vec(&payload)
        .map_err(|err| INVOCATION_FAILED.error(format!("failed to encode input: {err}")))?;
    write_file(&runtime_dir.join(INPUT_FILE), &encoded)?;
    let context = if foreign_settings(request)?.is_some() {
        &request.input
    } else {
        &payload
    };
    write_file(
        &runtime_dir.join(CONTEXT_FILE),
        &serde_json::to_vec(context).map_err(|error| INVALID_OUTPUT.error(error.to_string()))?,
    )?;
    // pre-created so a handler returning nothing leaves a readable, empty output file.
    write_output_file(&runtime_dir.join(OUTPUT_FILE))?;

    Ok(())
}

fn staging_dir(package_path: &Path) -> Result<InvocationDirectory, SendableError> {
    InvocationDirectory::create(package_path)
}

fn write_file(path: &Path, bytes: &[u8]) -> Result<(), SendableError> {
    fs::write(path, bytes).map_err(|err| {
        PACKAGE_UNREADABLE.error(format!("failed to write {}: {err}", path.display()))
    })
}

// The output file is created by the worker but replaced by the sandbox's unprivileged uid. A
// bind mount preserves the host uid, so the normal 0644 mode would make it read-only in a hardened
// container even though the mount itself is writable.
fn write_output_file(path: &Path) -> Result<(), SendableError> {
    write_file(path, b"")?;
    #[cfg(unix)]
    fs::set_permissions(path, fs::Permissions::from_mode(0o666)).map_err(|err| {
        PACKAGE_UNREADABLE.error(format!("failed to prepare {}: {err}", path.display()))
    })?;
    Ok(())
}

pub fn read_output_value(path: &Path, max_bytes: usize) -> Result<Value, SendableError> {
    let bytes = runinator_platform::filesystem::read_file_limited(path, max_bytes)
        .map_err(|err| INVALID_OUTPUT.error(format!("package returned no output: {err}")))?;
    let text = String::from_utf8(bytes)
        .map_err(|err| INVALID_OUTPUT.error(format!("package returned no output: {err}")))?;
    if text.trim().is_empty() {
        // a handler that returns nothing is legitimate; it just has no result to record.
        return Ok(Value::Null);
    }
    serde_json::from_str::<serde_json::Value>(&text)
        .map(Value::from)
        .map_err(|err| INVALID_OUTPUT.error(format!("package returned invalid json: {err}")))
}

fn map_sandbox_error(error: SandboxError, handler: &str) -> SendableError {
    match error {
        SandboxError::Cancelled => INVOCATION_CANCELED.error(format!("'{handler}' was canceled")),
        SandboxError::TimedOut(seconds) => {
            INVOCATION_TIMEOUT.error(format!("'{handler}' timed out after {seconds} seconds"))
        }
        SandboxError::RuntimeUnavailable(detail) => {
            RUNTIME_UNAVAILABLE.error(format!("this worker cannot run code packages: {detail}"))
        }
        other => INVOCATION_FAILED.error(other.to_string()),
    }
}

/// the last few lines of a stream, for an error message that has to fit in a status field.
fn tail(text: &str) -> String {
    let lines: Vec<&str> = text.lines().rev().take(5).collect();
    lines.into_iter().rev().collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
#[path = "runtime_tests.rs"]
mod tests;

mod invocation_outcome;
pub use invocation_outcome::InvocationOutcome;

mod invocation_runtime;
pub use invocation_runtime::InvocationRuntime;

mod container_paths;
pub use container_paths::ContainerPaths;
mod docker_invocation_runtime;
pub use docker_invocation_runtime::DockerInvocationRuntime;
pub(crate) mod host_process;
pub(crate) mod preparation_logs;
mod prepared_package;
pub(crate) mod process_logs;
pub use prepared_package::PreparedPackage;
mod host_invocation_runtime;
mod host_toolchain;
mod rust_toolchain;
pub use host_invocation_runtime::HostInvocationRuntime;
mod package_invocation_runtime;
pub use package_invocation_runtime::PackageInvocationRuntime;

pub fn run_host_process(request: crate::HostProcessRequest) -> Result<Value, SendableError> {
    use std::{collections::VecDeque, process::Command, sync::Mutex, time::Instant};
    let Some(program) = request.argv.first() else {
        return Err(crate::errors::INVALID_REQUEST.error("process argv must not be empty"));
    };
    let logs = Arc::new(process_logs::ProcessLogs {
        sink: request.logs,
        tail: Mutex::new(VecDeque::new()),
        capture: Mutex::new(Some((String::new(), String::new()))),
        truncated: std::sync::atomic::AtomicBool::new(false),
    });
    let mut command = Command::new(program);
    if !request.inherit_environment {
        command.env_clear();
    }
    command.args(&request.argv[1..]).envs(request.environment);
    for name in request.remove_environment {
        command.env_remove(name);
    }
    if let Some(directory) = request.working_directory {
        command.current_dir(directory);
    }
    host_process::run(
        &mut command,
        logs.clone(),
        Instant::now() + request.timeout,
        &request.cancellation,
    )?;
    let capture = logs
        .capture
        .lock()
        .map_err(|error| INVOCATION_FAILED.error(error.to_string()))?;
    let (stdout, stderr) = capture
        .as_ref()
        .ok_or_else(|| INVOCATION_FAILED.error("process capture missing"))?;
    Ok(runinator_models::json!({"stdout": stdout, "stderr": stderr, "status": 0}))
}

/// A failed process may report its provider error without losing the original error dictionary.
pub(crate) fn reported_error(directory: &Path) -> Option<SendableError> {
    let file = directory.join("error.json");
    if !file.exists() {
        return None;
    }
    let parse = (|| -> Result<SendableError, SendableError> {
        let bytes = runinator_platform::filesystem::read_file_limited(&file, 64 * 1024)
            .map_err(|error| INVALID_OUTPUT.error(error.to_string()))?;
        let value: serde_json::Value = serde_json::from_slice(&bytes)
            .map_err(|error| INVALID_OUTPUT.error(error.to_string()))?;
        if value["protocol"] != 1 || value["kind"] != "error" {
            return Err(INVALID_OUTPUT.error("invalid error protocol frame"));
        }
        let field = |name| {
            value[name]
                .as_str()
                .map(str::to_string)
                .ok_or_else(|| INVALID_OUTPUT.error("incomplete error protocol frame"))
        };
        let error = runinator_platform::errors::RuntimeError::from_report(
            field("code")?,
            field("key")?,
            field("message")?,
        )
        .map_err(|error| INVALID_OUTPUT.error(error.to_string()))?;
        Ok(Box::new(error))
    })();
    Some(parse.unwrap_or_else(|error| error))
}

/// Perform the same cached preparation as invocation without running an export.
pub fn prepare_package(
    request: &InvocationRequest,
    logs: Option<Arc<dyn LineSink>>,
    token: CancellationToken,
) -> Result<crate::PackagePreparation, SendableError> {
    let request = &request.with_effective_execution();
    use std::{
        collections::VecDeque,
        sync::{Mutex, atomic::AtomicBool},
        time::Instant,
    };
    request
        .runtime
        .validate()
        .map_err(|error| crate::errors::INVALID_REQUEST.error(error.to_string()))?;
    let started = Instant::now();
    let deadline = started + Duration::from_secs(request.effective_timeout_secs());
    let (prepared, python) = match request.runtime.execution {
        runinator_models::packages::PackageExecutionMode::Host => {
            let logs = Arc::new(process_logs::ProcessLogs {
                sink: logs,
                tail: Mutex::new(VecDeque::new()),
                capture: Mutex::new(None),
                truncated: AtomicBool::new(false),
            });
            let (prepared, toolchain) =
                HostInvocationRuntime.prepare(request, logs, deadline, &token)?;
            let python = toolchain
                .python
                .map(|_| host_toolchain::environment_python(&prepared.directory));
            (prepared, python)
        }
        runinator_models::packages::PackageExecutionMode::Container => (
            DockerInvocationRuntime::new()
                .prepare(request, logs, deadline, &token)?
                .0,
            None,
        ),
    };
    Ok(crate::PackagePreparation {
        runtime: request.runtime.runtime.clone(),
        directory: prepared.directory.clone(),
        python,
        source_digest: crate::source_digest(&request.package_path)
            .map_err(|error| PACKAGE_UNREADABLE.error(error.to_string()))?,
        duration_millis: started.elapsed().as_millis().try_into().unwrap_or(u64::MAX),
        _lease: prepared,
    })
}

pub fn managed_python_executable() -> Result<std::path::PathBuf, SendableError> {
    host_toolchain::python_executable()
}

pub(crate) fn foreign_settings(
    request: &InvocationRequest,
) -> Result<Option<crate::ForeignInvocation>, SendableError> {
    let settings = request
        .context
        .get("foreign_code")
        .map(|value| value.decode::<crate::ForeignInvocation>())
        .transpose()
        .map_err(|error| crate::errors::INVALID_REQUEST.error(error.to_string()))?;
    if let Some(settings) = &settings
        && (settings.protocol != 1
            || settings.max_output_bytes == 0
            || settings.max_output_bytes > 64 * 1024 * 1024)
    {
        return Err(
            crate::errors::INVALID_REQUEST.error("invalid foreign code ABI or output budget")
        );
    }
    Ok(settings)
}
pub(crate) fn max_output_bytes(request: &InvocationRequest) -> Result<usize, SendableError> {
    Ok(foreign_settings(request)?.map_or(
        runinator_sandbox::SandboxLimits::default().max_output_bytes,
        |settings| settings.max_output_bytes,
    ))
}
pub(crate) fn apply_build_toolchain(
    request: &InvocationRequest,
    command: &mut Vec<String>,
) -> Result<(), SendableError> {
    if let Some(settings) = foreign_settings(request)? {
        let default =
            runinator_models::foreign_language_runtime::ForeignLanguageRuntime::for_language(
                &request.runtime.runtime,
            )
            .map(|runtime| runtime.executable.to_string());
        if default.as_deref() != Some(&settings.toolchain.executable)
            && let Some(executable) = command.first_mut()
        {
            *executable = settings.toolchain.executable;
        }
        let position = if matches!(
            command.get(1).map(String::as_str),
            Some("build" | "run" | "ocamlopt")
        ) {
            2
        } else {
            1
        };
        command.splice(position..position, settings.toolchain.build_args);
    }
    Ok(())
}
pub(crate) fn apply_run_toolchain(
    request: &InvocationRequest,
    command: &mut Vec<String>,
) -> Result<(), SendableError> {
    let Some(settings) = foreign_settings(request)? else {
        return Ok(());
    };
    let adapter = crate::languages::adapter_for_request(request)?;
    if adapter.preparation("/adapter", "/environment").is_empty() {
        command[0] = settings.toolchain.executable;
        command.splice(1..1, settings.toolchain.build_args);
        command.extend(settings.toolchain.run_args);
    } else if command.get(1).is_some_and(|argument| argument == "-c") {
        if let Some(script) = command.get_mut(2) {
            let arguments = settings
                .toolchain
                .run_args
                .iter()
                .map(|argument| format!("'{}'", argument.replace('\'', "'\\''")))
                .collect::<Vec<_>>()
                .join(" ");
            *script = script.replace(" < ", &format!(" {arguments} < "));
        }
    } else {
        command.extend(settings.toolchain.run_args);
    }
    Ok(())
}

pub fn describe_package(
    request: &crate::PackageDescribeRequest,
    logs: Option<Arc<dyn LineSink>>,
    token: CancellationToken,
) -> Result<Value, SendableError> {
    use std::{
        collections::VecDeque,
        process::Command,
        sync::{Mutex, atomic::AtomicBool},
        time::Instant,
    };
    if request.invocation.runtime.execution
        != runinator_models::packages::PackageExecutionMode::Host
        || crate::languages::adapter_for_request(&request.invocation)?.family() != "python"
    {
        return Err(crate::errors::INVALID_REQUEST
            .error("automatic metadata discovery requires a host Python package"));
    }
    let started = Instant::now();
    let deadline = started + Duration::from_secs(request.invocation.effective_timeout_secs());
    let logs = Arc::new(process_logs::ProcessLogs {
        sink: logs,
        tail: Mutex::new(VecDeque::new()),
        capture: Mutex::new(None),
        truncated: AtomicBool::new(false),
    });
    let (prepared, toolchain) =
        HostInvocationRuntime.prepare(&request.invocation, logs.clone(), deadline, &token)?;
    let output_logs = Arc::new(process_logs::ProcessLogs {
        sink: preparation_logs::diagnostic_sink(logs.sink.clone()),
        tail: Mutex::new(VecDeque::new()),
        capture: Mutex::new(Some((String::new(), String::new()))),
        truncated: AtomicBool::new(false),
    });
    let mut command = Command::new(host_toolchain::environment_python(&prepared.directory));
    toolchain.configure(&mut command);
    command
        .args([
            "-B",
            "-m",
            "runinator_sdk",
            "describe",
            &request.module,
            "--name",
            &request.name,
            "--namespace",
            &request.namespace,
            "--directory",
        ])
        .arg(&request.invocation.package_path)
        .env("PYTHONPATH", prepared.directory.join("adapter"))
        .current_dir(&request.invocation.package_path);
    if let Some(provider) = &request.provider {
        command.args(["--provider", provider]);
    }
    host_process::run(&mut command, output_logs.clone(), deadline, &token)?;
    let capture = output_logs
        .capture
        .lock()
        .map_err(|error| INVALID_OUTPUT.error(error.to_string()))?;
    let (stdout, _) = capture
        .as_ref()
        .ok_or_else(|| INVALID_OUTPUT.error("metadata discovery returned no output"))?;
    let mut manifest = serde_json::from_str::<serde_json::Value>(stdout).map_err(|error| {
        INVALID_OUTPUT.error(format!("metadata discovery returned invalid JSON: {error}"))
    })?;
    manifest["runtime"] = serde_json::to_value(&request.invocation.runtime)
        .map_err(|error| INVALID_OUTPUT.error(error.to_string()))?;
    Ok(manifest.into())
}

mod source_schema;
pub use source_schema::regenerate_package_schema;
