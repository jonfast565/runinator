//! foreign code behavior for the workflow interpreter.

use runinator_models::value::Value;

mod foreign_language_runtime;
use foreign_language_runtime::ForeignLanguageRuntime;

/// Complete the authoring-time `std.code` payload at the durable effect boundary. The runtime and
/// context are run inputs, not authored source: both are frozen into the effect so a retry cannot
/// observe a later settings edit or a later continuation state.
pub(super) fn enrich_foreign_code_input(input: Value, context: &Value) -> Result<Value, String> {
    enrich_code_input(input, context, true)
}

pub(super) fn enrich_inline_code_input(input: Value, context: &Value) -> Result<Value, String> {
    enrich_code_input(input, context, false)
}

fn enrich_code_input(
    mut input: Value,
    context: &Value,
    legacy_wrapper: bool,
) -> Result<Value, String> {
    let object = input
        .as_object_mut()
        .ok_or_else(|| "foreign compute configuration must be an object".to_string())?;
    let language = object
        .get("language")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let runtime = ForeignLanguageRuntime::for_language(language).ok_or_else(|| {
        format!(
            "unsupported foreign language '{language}'; supported languages: {}",
            runinator_models::foreign_languages::ForeignLanguage::supported_names()
        )
    })?;
    let configured = context
        .get("config")
        .and_then(|config| config.get("foreign_languages"))
        .and_then(|languages| languages.get(runtime.canonical))
        .cloned();
    if configured.as_ref().is_some_and(|value| !value.is_object()) {
        return Err(format!(
            "config.foreign_languages.{} must be a runtime object",
            runtime.canonical
        ));
    }
    if configured
        .as_ref()
        .is_some_and(|value| value.get("setup_script").is_some())
    {
        return Err(format!(
            "config.foreign_languages.{} uses retired setup_script; use prepare command arrays",
            runtime.canonical
        ));
    }
    let authored_runtime = if legacy_wrapper {
        None
    } else {
        object.get("runtime").cloned()
    };
    if authored_runtime
        .as_ref()
        .is_some_and(|value| !value.is_object())
    {
        return Err("inline runtime must be an object".into());
    }
    let mut runtime_object = runinator_models::json!({
        "image": runtime.image,
        "execution": "container",
        "prepare": if legacy_wrapper { runtime.prepare } else { Vec::<Vec<String>>::new() },
        "network": true,
        "environment": {},
        "toolchain": {
            "executable": runtime.executable,
            "build_args": [],
            "run_args": [],
        },
        "limits": {
            "memory_mb": 2048,
            "cpu_millis": 2000,
            "pids": 256,
            "tmpfs_mb": 512,
            "max_output_bytes": 1048576,
        },
    });
    if let Some(configured) = configured {
        runtime_object.merge_overlay(configured);
    }
    if let Some(authored) = authored_runtime {
        runtime_object.merge_overlay(authored);
    }
    object.insert(
        "language".into(),
        Value::String(runtime.canonical.to_string()),
    );
    object.insert("context".into(), context.clone());
    object.insert("runtime".into(), runtime_object);
    Ok(input)
}

#[cfg(test)]
#[path = "foreign_code_tests.rs"]
mod foreign_code_tests;
