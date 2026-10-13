//! Retained executable source names the same immutable packages as its compiled instructions.

use crate::WorkflowValidationError;
use runinator_models::{
    invocation::{CallableTarget, EffectClass, InvocationInstruction, InvocationProgram},
    packages::PackageBinding,
    value::Value,
};

/// Rewrite only callable expressions, preserving literal data and each instruction's exact pin.
pub fn canonicalize_package_call_source(
    source: &mut Value,
    program: &InvocationProgram,
) -> Result<(), WorkflowValidationError> {
    let mut calls = Vec::new();
    collect_calls(program, &mut calls);
    rewrite(source, &mut calls)
}

fn collect_calls(
    program: &InvocationProgram,
    calls: &mut Vec<(PackageBinding, Vec<String>, bool)>,
) {
    for instruction in &program.instructions {
        match instruction {
            InvocationInstruction::Call {
                target: CallableTarget::Packaged { binding },
                names,
                ..
            } => calls.push((binding.clone(), names.clone(), false)),
            InvocationInstruction::Closure { body, .. } => collect_calls(body, calls),
            _ => {}
        }
    }
}

fn rewrite(
    source: &mut Value,
    calls: &mut [(PackageBinding, Vec<String>, bool)],
) -> Result<(), WorkflowValidationError> {
    match source {
        Value::Array(values) => {
            for value in values {
                rewrite(value, calls)?;
            }
        }
        Value::Object(object) => {
            if object.contains_key("$literal") || object.contains_key("$ref") {
                return Ok(());
            }
            if let Some(name) = object
                .get("$call")
                .and_then(Value::as_str)
                .map(str::to_owned)
            {
                if let Some(arguments) = object.get_mut("args") {
                    rewrite(arguments, calls)?;
                }
                if let Some((binding, labels, used)) = calls
                    .iter_mut()
                    .find(|(binding, _, used)| !*used && matches_name(binding, &name))
                {
                    let argc = object
                        .get("args")
                        .and_then(Value::as_array)
                        .map_or(0, Vec::len);
                    if labels.len() != argc {
                        return Err(WorkflowValidationError::InvalidComputeProgram(format!(
                            "source call '{name}' does not match its frozen argument labels"
                        )));
                    }
                    object.insert(
                        "$call".into(),
                        Value::String(format!(
                            "{}@{}.{}",
                            binding.canonical_provider_name(),
                            binding.version,
                            binding.export_name
                        )),
                    );
                    object.insert(
                        "names".into(),
                        Value::Array(labels.iter().cloned().map(Value::String).collect()),
                    );
                    *used = true;
                }
                return Ok(());
            }
            // Program control flow compiles its condition before each branch, and call operands
            // compile before the call. Keep that order when selecting repeated frozen references.
            if object.contains_key("$if") {
                for key in ["$if", "then", "else"] {
                    if let Some(value) = object.get_mut(key) {
                        rewrite(value, calls)?;
                    }
                }
            } else if object.contains_key("$apply") {
                for key in ["$apply", "args"] {
                    if let Some(value) = object.get_mut(key) {
                        rewrite(value, calls)?;
                    }
                }
            } else {
                for value in object.values_mut() {
                    rewrite(value, calls)?;
                }
            }
        }
        _ => {}
    }
    Ok(())
}

fn matches_name(binding: &PackageBinding, name: &str) -> bool {
    name == format!(
        "{}@{}.{}",
        binding.canonical_provider_name(),
        binding.version,
        binding.export_name
    ) || name
        == format!(
            "{}.{}",
            binding.canonical_provider_name(),
            binding.export_name
        )
        || name == binding.call_path()
        || (binding.authoring_provider.as_deref() == Some("std")
            && name == binding.export_name
            && crate::intrinsic_effect(name) == EffectClass::Durable)
}

#[cfg(test)]
#[path = "source_pins_tests.rs"]
mod tests;
