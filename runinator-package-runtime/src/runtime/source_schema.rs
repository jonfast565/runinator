//! Passive schema regeneration; authored code, macros, imports and setup are never executed.

mod contracts;
mod rust_source;
mod schema_budget;

#[cfg(test)]
#[path = "source_schema/native_tests.rs"]
mod native_tests;

use runinator_models::{packages::PackageSchemaRequest, value::Value};
use runinator_platform::{
    cancellation_token::CancellationToken, errors::SendableError, validation::Validate,
};
use std::{
    collections::VecDeque,
    fs,
    sync::{Arc, Mutex, atomic::AtomicBool},
    time::{Duration, Instant},
};

use super::{InvocationDirectory, host_process, host_toolchain, process_logs::ProcessLogs};
use crate::errors::{INVALID_OUTPUT, INVALID_REQUEST, PACKAGE_UNREADABLE};

pub fn regenerate_package_schema(
    request: &PackageSchemaRequest,
    token: &CancellationToken,
) -> Result<Value, SendableError> {
    request
        .validate()
        .map_err(|error| INVALID_REQUEST.error(error.to_string()))?;
    let runtime = request
        .manifest
        .pointer("/runtime/runtime")
        .and_then(Value::as_str)
        .ok_or_else(|| INVALID_REQUEST.error("runtime is missing"))?;
    let family = crate::languages::adapter_for(runtime)
        .map(|(adapter, _)| adapter.family())
        .unwrap_or("custom");
    let roots = request
        .sources
        .iter()
        .filter(|(path, _)| path.starts_with("runinator-api.") && !path.contains('/'))
        .map(|(path, source)| (path.clone(), source.clone()))
        .collect::<std::collections::BTreeMap<_, _>>();
    if family == "python" && roots.is_empty() {
        return run_python_schema(request, token, None);
    }
    let scoped;
    let request = if roots.is_empty() {
        request
    } else {
        scoped = PackageSchemaRequest {
            manifest: request.manifest.clone(),
            sources: roots,
        };
        &scoped
    };
    let budget = schema_budget::SchemaBudget::new(token);
    let declared = contracts::source_declarations(request, &budget)?;
    let mut inferred = Vec::new();
    if !matches!(family, "rust" | "custom" | "python" | "bash" | "perl") {
        let mut manifest = serde_json::to_value(&request.manifest)
            .map_err(|error| INVALID_REQUEST.error(error.to_string()))?;
        let exports = manifest["exports"]
            .as_array_mut()
            .ok_or_else(|| INVALID_REQUEST.error("exports must be an array"))?;
        exports
            .retain(|export| !declared.contains_key(export["name"].as_str().unwrap_or_default()));
        if !exports.is_empty() {
            let native_request = PackageSchemaRequest {
                manifest: manifest.into(),
                sources: request.sources.clone(),
            };
            let response = run_python_schema(&native_request, token, Some(family))?;
            inferred = serde_json::from_value(
                serde_json::to_value(response)
                    .map_err(|error| INVALID_OUTPUT.error(error.to_string()))?,
            )
            .map_err(|error| INVALID_OUTPUT.error(error.to_string()))?;
        }
    }
    contracts::regenerate(request, family, &budget, &inferred)
}

fn run_python_schema(
    request: &PackageSchemaRequest,
    token: &CancellationToken,
    family: Option<&str>,
) -> Result<Value, SendableError> {
    let directory = InvocationDirectory::create(&std::env::temp_dir().join("schema"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(directory.path(), fs::Permissions::from_mode(0o700))
            .map_err(|error| PACKAGE_UNREADABLE.error(error.to_string()))?;
    }
    for (path, contents) in runinator_package_sdk::PYTHON_FILES {
        let destination = directory.join(path);
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent)
                .map_err(|error| PACKAGE_UNREADABLE.error(error.to_string()))?;
        }
        fs::write(destination, contents)
            .map_err(|error| PACKAGE_UNREADABLE.error(error.to_string()))?;
    }
    fs::write(
        directory.join("input.json"),
        serde_json::to_vec(request).map_err(|error| INVALID_REQUEST.error(error.to_string()))?,
    )
    .map_err(|error| PACKAGE_UNREADABLE.error(error.to_string()))?;
    let mut command = std::process::Command::new(host_toolchain::python_executable()?);
    command
        .args([
            "-I",
            "-S",
            "-B",
            "-c",
            r#"
import json, sys
from pathlib import Path
sys.path.insert(0, sys.argv[1])
request = json.loads(Path(sys.argv[1], 'input.json').read_text())
try:
    if sys.argv[2]:
        from runinator_sdk.native_annotations import infer
        result = {'manifest': infer(request['sources'], request['manifest'], sys.argv[2])}
    else:
        from runinator_sdk.source import describe_source
        result = {'manifest': describe_source(request['sources'], request['manifest'])}
except (ValueError, TypeError, SyntaxError, KeyError, RecursionError) as error:
    result = {'error': str(error)}
print(json.dumps(result, allow_nan=False))
"#,
        ])
        .arg(directory.path())
        .arg(family.unwrap_or(""))
        .current_dir(directory.path());
    let logs = Arc::new(ProcessLogs {
        sink: None,
        tail: Mutex::new(VecDeque::new()),
        capture: Mutex::new(Some((String::new(), String::new()))),
        truncated: AtomicBool::new(false),
    });
    host_process::run(
        &mut command,
        logs.clone(),
        Instant::now() + Duration::from_secs(10),
        token,
    )?;
    let capture = logs
        .capture
        .lock()
        .map_err(|_| INVALID_OUTPUT.error("schema capture unavailable"))?;
    let stdout = &capture
        .as_ref()
        .ok_or_else(|| INVALID_OUTPUT.error("schema output missing"))?
        .0;
    let response: Value =
        serde_json::from_str(stdout).map_err(|error| INVALID_OUTPUT.error(error.to_string()))?;
    if let Some(error) = response.get("error") {
        return Err(INVALID_REQUEST.error(format!("source schema: {error}")));
    }
    response
        .get("manifest")
        .cloned()
        .ok_or_else(|| INVALID_OUTPUT.error("schema manifest missing"))
}
