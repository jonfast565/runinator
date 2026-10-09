//! where an invocation actually executes.
//!
//! the seam is here rather than in `runinator-sandbox` because *this* is the decision that varies:
//! a host worker runs a container locally, and a kubernetes worker will one day submit a Job. both
//! are "run this packaged function"; only one of them is `docker run`.

use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

use runinator_models::value::Value;
use runinator_platform::cancellation_token::CancellationToken;
use runinator_platform::errors::SendableError;
use runinator_sandbox::{
    ContainerRunner, ContainerSpec, DockerRunner, LineSink, Mount, SandboxError, SandboxLimits,
};
use uuid::Uuid;

use crate::errors::{
    INVALID_OUTPUT, INVOCATION_CANCELED, INVOCATION_FAILED, INVOCATION_TIMEOUT, PACKAGE_UNREADABLE,
    RUNTIME_UNAVAILABLE,
};
use crate::languages::{RuntimeAdapter, adapter_for, image_for};
use crate::request::InvocationRequest;

/// where the package is mounted inside the container.
const PACKAGE_DIR: &str = "/package";
/// where the shim, the input, and the output live. writable; the package mount is not.
const RUNTIME_DIR: &str = "/runinator";
const INPUT_FILE: &str = "input.json";
const OUTPUT_FILE: &str = "output.json";
const SETUP_FILE: &str = "setup.sh";

/// executes one packaged-function invocation.

/// runs an invocation in a local container.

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
        // a setup script installs into the image's own filesystem, so it needs a writable root; a
        // package that does not have one keeps the read-only default.
        read_only_root: request
            .runtime
            .setup_script
            .as_ref()
            .is_none_or(|script| script.trim().is_empty()),
        tmpfs_mb: Some(declared.tmp_mb.max(1)),
        ..SandboxLimits::default()
    }
}

// run the setup script, then exec the shim. `set -eu` so a failed install fails the invocation
// rather than running the handler against half-installed dependencies.
fn setup_wrapped_command(command: Vec<String>) -> Vec<String> {
    let inner = command
        .iter()
        .map(|part| format!("'{}'", part.replace('\'', "'\\''")))
        .collect::<Vec<_>>()
        .join(" ");
    vec![
        "sh".into(),
        "-c".into(),
        format!("set -eu; . {RUNTIME_DIR}/{SETUP_FILE}; exec {inner}"),
    ]
}

// prepare files in invocation order; the package itself remains read-only.
fn prepare_runtime_files(
    runtime_dir: &Path,
    adapter: &dyn RuntimeAdapter,
    request: &InvocationRequest,
) -> Result<Vec<String>, SendableError> {
    write_file(
        &runtime_dir.join(adapter.shim_filename()),
        adapter.shim_source().as_bytes(),
    )?;
    let payload = runinator_models::json!({
        "input": request.input.clone(),
        "context": request.context.clone(),
    });
    let encoded = serde_json::to_vec(&payload)
        .map_err(|err| INVOCATION_FAILED.error(format!("failed to encode input: {err}")))?;
    write_file(&runtime_dir.join(INPUT_FILE), &encoded)?;
    // pre-created so a handler returning nothing leaves a readable, empty output file.
    write_output_file(&runtime_dir.join(OUTPUT_FILE))?;

    let Some(script) = request
        .runtime
        .setup_script
        .as_ref()
        .filter(|script| !script.trim().is_empty())
    else {
        return Ok(adapter.command(RUNTIME_DIR));
    };
    write_file(&runtime_dir.join(SETUP_FILE), script.as_bytes())?;
    Ok(setup_wrapped_command(adapter.command(RUNTIME_DIR)))
}

fn staging_dir(package_path: &Path) -> Result<std::path::PathBuf, SendableError> {
    let base = package_path
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(std::env::temp_dir);
    let directory = base.join(format!("invocation-{}", Uuid::new_v4().simple()));
    fs::create_dir_all(&directory).map_err(|err| {
        PACKAGE_UNREADABLE.error(format!("failed to create invocation directory: {err}"))
    })?;
    // The sandbox runs as an unprivileged uid that is different from the worker's. It only needs
    // to traverse this private, UUID-named directory to read the staged files and replace the
    // pre-created output; it must not be able to list or add unrelated files to it.
    #[cfg(unix)]
    fs::set_permissions(&directory, fs::Permissions::from_mode(0o711)).map_err(|err| {
        PACKAGE_UNREADABLE.error(format!("failed to prepare invocation directory: {err}"))
    })?;
    Ok(directory)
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

fn read_output(path: &Path, max_bytes: usize) -> Result<Value, SendableError> {
    let bytes = runinator_platform::filesystem::read_file_limited(path, max_bytes)
        .map_err(|err| INVALID_OUTPUT.error(format!("function returned no output: {err}")))?;
    let text = String::from_utf8(bytes)
        .map_err(|err| INVALID_OUTPUT.error(format!("function returned no output: {err}")))?;
    if text.trim().is_empty() {
        // a handler that returns nothing is legitimate; it just has no result to record.
        return Ok(Value::Null);
    }
    serde_json::from_str::<serde_json::Value>(&text)
        .map(Value::from)
        .map_err(|err| INVALID_OUTPUT.error(format!("function returned invalid json: {err}")))
}

fn map_sandbox_error(error: SandboxError, handler: &str) -> SendableError {
    match error {
        SandboxError::Cancelled => INVOCATION_CANCELED.error(format!("'{handler}' was canceled")),
        SandboxError::TimedOut(seconds) => {
            INVOCATION_TIMEOUT.error(format!("'{handler}' timed out after {seconds} seconds"))
        }
        SandboxError::RuntimeUnavailable(detail) => RUNTIME_UNAVAILABLE.error(format!(
            "this worker cannot run packaged functions: {detail}"
        )),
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

mod docker_invocation_runtime;
pub use docker_invocation_runtime::DockerInvocationRuntime;
