//! Freeze authoring provider identities into immutable code-package calls before persistence.
use runinator_models::{
    invocation::{CallableTarget, InvocationInstruction, InvocationModule, InvocationProgram},
    packages::{
        PACKAGES_INVOKE, PACKAGES_PROVIDER, PACKAGES_RUNNER_LABEL, PackageBinding,
        PackageCatalogEntry,
    },
    value::Value,
    workflows::{WorkflowAction, WorkflowDefinition, WorkflowNodeKind},
};

pub fn bind_workflow_packages(
    workflow: &mut WorkflowDefinition,
    catalog: &[PackageCatalogEntry],
) -> Result<(), String> {
    for node in &mut workflow.definition.nodes {
        for action in node.action.iter_mut().chain(node.compensation.iter_mut()) {
            bind_action(action, catalog)?;
        }
        if node.kind == WorkflowNodeKind::Invocation
            && let Some(value) = node.parameters.get("module")
        {
            let mut module: InvocationModule = value
                .decode()
                .map_err(|error| format!("invalid invocation module: {error}"))?;
            bind_program(&mut module.entry, catalog)?;
            for function in &mut module.functions {
                bind_program(&mut function.body, catalog)?;
            }
            let mut parameters = node.parameters.as_value().clone();
            parameters
                .as_object_mut()
                .ok_or("invocation parameters must be an object")?
                .insert(
                    "module".into(),
                    Value::encode(&module).map_err(|error| error.to_string())?,
                );
            node.parameters = runinator_models::workflows::WorkflowObject::from_value(parameters)?;
        }
    }
    if workflow.definition.metadata.get("workspace").is_some() {
        let key = "workspace.checkpoint";
        let pinned = workflow
            .definition
            .metadata
            .get("execution_packages")
            .and_then(|pins| pins.get(key))
            .cloned();
        if pinned.is_none()
            && let Some(entry) = resolve(catalog, "workspace", "checkpoint")?
        {
            let metadata = workflow
                .definition
                .metadata
                .as_object_mut()
                .ok_or("workflow metadata must be an object")?;
            let pins = metadata
                .entry("execution_packages")
                .or_insert_with(|| runinator_models::json!({}));
            pins.as_object_mut()
                .ok_or("execution_packages must be an object")?
                .insert(
                    key.into(),
                    Value::encode(&entry.binding()).map_err(|error| error.to_string())?,
                );
        }
    }
    Ok(())
}

fn resolve<'a>(
    catalog: &'a [PackageCatalogEntry],
    provider: &str,
    function: &str,
) -> Result<Option<&'a PackageCatalogEntry>, String> {
    let entries: Vec<_> = catalog
        .iter()
        .filter(|entry| entry.matches_call(provider, function))
        .collect();
    if entries.iter().any(|entry| {
        entries
            .first()
            .is_some_and(|first| first.package_id != entry.package_id)
    }) {
        return Err(format!(
            "call '{provider}.{function}' has ambiguous package identities"
        ));
    }
    Ok(entries.into_iter().max_by_key(|entry| entry.version))
}

fn bind_action(action: &mut WorkflowAction, catalog: &[PackageCatalogEntry]) -> Result<(), String> {
    if action.package_binding.is_some() {
        return Ok(());
    }
    let Some(entry) = resolve(catalog, &action.provider, &action.function)? else {
        return Ok(());
    };
    let input = action.configuration.as_value().clone();
    action.configuration = runinator_models::workflows::WorkflowObject::from_value(
        runinator_models::json!({"input":input}),
    )?;
    action.package_binding = Some(entry.binding());
    action.provider = PACKAGES_PROVIDER.into();
    action.function = PACKAGES_INVOKE.into();
    action
        .required_labels
        .entry("runner".into())
        .or_insert_with(|| PACKAGES_RUNNER_LABEL.into());
    Ok(())
}

fn bind_program(
    program: &mut InvocationProgram,
    catalog: &[PackageCatalogEntry],
) -> Result<(), String> {
    for instruction in &mut program.instructions {
        match instruction {
            InvocationInstruction::Call {
                target,
                argc,
                names,
                ..
            } => {
                let (provider, function, required) = match target {
                    CallableTarget::Provider { provider, function } => {
                        (provider.clone(), function.clone(), false)
                    }
                    CallableTarget::Intrinsic { name }
                        if runinator_compute::intrinsic_effect(name)
                            == runinator_models::invocation::EffectClass::Durable =>
                    {
                        ("std".into(), name.clone(), true)
                    }
                    _ => continue,
                };
                let Some(entry) = resolve(catalog, &provider, &function)? else {
                    if required {
                        return Err(format!(
                            "durable intrinsic '{function}' requires a promoted std package export"
                        ));
                    }
                    continue;
                };
                let positional = argc
                    .checked_sub(names.len())
                    .ok_or("invocation has more argument labels than arguments")?;
                if positional > entry.input.len() {
                    return Err(format!(
                        "call '{provider}.{function}' has too many positional arguments"
                    ));
                }
                let mut labels = entry
                    .input
                    .iter()
                    .take(positional)
                    .map(|parameter| parameter.name.clone())
                    .collect::<Vec<_>>();
                for name in names.iter() {
                    if labels.contains(name)
                        || !entry.input.iter().any(|parameter| parameter.name == *name)
                    {
                        return Err(format!(
                            "call '{provider}.{function}' has an unknown or duplicate argument name '{name}'"
                        ));
                    }
                    labels.push(name.clone());
                }
                *names = labels;
                *target = CallableTarget::Packaged {
                    binding: entry.binding(),
                };
            }
            InvocationInstruction::Closure { body, .. } => bind_program(body, catalog)?,
            _ => {}
        }
    }
    Ok(())
}

/// All immutable executable references, including compute calls and implicit workspace effects.
pub fn package_bindings(
    workflow: &WorkflowDefinition,
) -> Result<Vec<(String, PackageBinding)>, String> {
    let mut bindings = Vec::new();
    for node in &workflow.definition.nodes {
        for action in node.action.iter().chain(node.compensation.iter()) {
            if let Some(binding) = &action.package_binding {
                bindings.push((node.id.clone(), binding.clone()));
            }
        }
        if node.kind == WorkflowNodeKind::Invocation
            && let Some(value) = node.parameters.get("module")
        {
            let module: InvocationModule = value
                .decode()
                .map_err(|error| format!("invalid invocation module: {error}"))?;
            collect_program(&module.entry, &node.id, &mut bindings);
            for function in &module.functions {
                collect_program(&function.body, &node.id, &mut bindings);
            }
        }
    }
    if let Some(pins) = workflow
        .definition
        .metadata
        .get("execution_packages")
        .and_then(Value::as_object)
    {
        for (name, value) in pins {
            bindings.push((
                name.clone(),
                value
                    .decode()
                    .map_err(|error| format!("invalid execution package: {error}"))?,
            ));
        }
    }
    Ok(bindings)
}

fn collect_program(
    program: &InvocationProgram,
    node_id: &str,
    bindings: &mut Vec<(String, PackageBinding)>,
) {
    for instruction in &program.instructions {
        match instruction {
            InvocationInstruction::Call {
                target: CallableTarget::Packaged { binding },
                ..
            } => bindings.push((node_id.into(), binding.clone())),
            InvocationInstruction::Closure { body, .. } => collect_program(body, node_id, bindings),
            _ => {}
        }
    }
}

/// Transform every executable pin, preserving its retained source selectors when its release
/// changes. Pack publication uses this to replace provisional identities in one complete pass.
pub fn transform_package_bindings<F>(
    workflow: &mut WorkflowDefinition,
    mut transform: F,
) -> Result<(), String>
where
    F: FnMut(&str, &mut PackageBinding) -> Result<(), String>,
{
    let mut replacements = Vec::<(PackageBinding, PackageBinding)>::new();
    let mut visit = |name: &str, binding: &mut PackageBinding| {
        let original = binding.clone();
        transform(name, binding)?;
        if original != *binding {
            replacements.push((original, binding.clone()));
        }
        Ok(())
    };
    for node in &mut workflow.definition.nodes {
        for action in node.action.iter_mut().chain(node.compensation.iter_mut()) {
            if let Some(binding) = &mut action.package_binding {
                visit(&node.id, binding)?;
            }
        }
        if node.kind == WorkflowNodeKind::Invocation
            && let Some(value) = node.parameters.get("module")
        {
            let mut module: InvocationModule = value
                .decode()
                .map_err(|error| format!("invalid invocation module: {error}"))?;
            transform_program(&mut module.entry, &node.id, &mut visit)?;
            for function in &mut module.functions {
                transform_program(&mut function.body, &node.id, &mut visit)?;
            }
            let mut parameters = node.parameters.as_value().clone();
            parameters
                .as_object_mut()
                .ok_or("invocation parameters must be an object")?
                .insert(
                    "module".into(),
                    Value::encode(&module).map_err(|error| error.to_string())?,
                );
            node.parameters = runinator_models::workflows::WorkflowObject::from_value(parameters)?;
        }
    }
    if let Some(pins) = workflow
        .definition
        .metadata
        .get_mut("execution_packages")
        .and_then(Value::as_object_mut)
    {
        for (name, value) in pins {
            let mut binding: PackageBinding = value
                .decode()
                .map_err(|error| format!("invalid execution package: {error}"))?;
            visit(name, &mut binding)?;
            *value = Value::encode(&binding).map_err(|error| error.to_string())?;
        }
    }
    if replacements.is_empty() {
        return Ok(());
    }
    for node in &mut workflow.definition.nodes {
        if node.kind == WorkflowNodeKind::Invocation
            && let Some(source) = node.parameters.get("source")
        {
            let mut source = source.clone();
            rewrite_rebound_source(&mut source, &replacements);
            let mut parameters = node.parameters.as_value().clone();
            parameters
                .as_object_mut()
                .ok_or("invocation parameters must be an object")?
                .insert("source".into(), source);
            node.parameters = runinator_models::workflows::WorkflowObject::from_value(parameters)?;
        }
    }
    if let Some(functions) = workflow
        .definition
        .metadata
        .get_mut("functions")
        .and_then(Value::as_array_mut)
    {
        for function in functions {
            for field in ["body", "program"] {
                if let Some(source) = function.get_mut(field) {
                    rewrite_rebound_source(source, &replacements);
                }
            }
        }
    }
    if let Some(imports) = workflow
        .definition
        .metadata
        .pointer_mut("/rexrap/imports")
        .and_then(Value::as_array_mut)
    {
        for import in imports {
            if import.get("kind").and_then(Value::as_str) != Some("packages") {
                continue;
            }
            if let Some((_, new)) = replacements.iter().find(|(old, _)| {
                import.get("path").and_then(Value::as_str) == Some(old.package_path().as_str())
                    && import
                        .get("revision")
                        .and_then(Value::as_i64)
                        .is_none_or(|revision| revision == old.version)
            }) {
                let object = import
                    .as_object_mut()
                    .ok_or("package import must be an object")?;
                object.insert("path".into(), Value::String(new.package_path()));
                object.insert("revision".into(), Value::from(new.version));
            }
        }
    }
    Ok(())
}

fn transform_program<F>(
    program: &mut InvocationProgram,
    name: &str,
    visit: &mut F,
) -> Result<(), String>
where
    F: FnMut(&str, &mut PackageBinding) -> Result<(), String>,
{
    for instruction in &mut program.instructions {
        match instruction {
            InvocationInstruction::Call {
                target: CallableTarget::Packaged { binding },
                ..
            } => visit(name, binding)?,
            InvocationInstruction::Closure { body, .. } => transform_program(body, name, visit)?,
            _ => {}
        }
    }
    Ok(())
}

fn rewrite_rebound_source(value: &mut Value, replacements: &[(PackageBinding, PackageBinding)]) {
    match value {
        Value::Array(values) => {
            for value in values {
                rewrite_rebound_source(value, replacements);
            }
        }
        Value::Object(object) => {
            if object.contains_key("$literal") {
                return;
            }
            if let Some(name) = object.get("$call").and_then(Value::as_str)
                && let Some((_, new)) = replacements.iter().find(|(old, _)| {
                    name == format!(
                        "{}@{}.{}",
                        old.canonical_provider_name(),
                        old.version,
                        old.export_name
                    ) || name == old.call_path()
                })
            {
                object.insert(
                    "$call".into(),
                    Value::String(format!(
                        "{}@{}.{}",
                        new.canonical_provider_name(),
                        new.version,
                        new.export_name
                    )),
                );
            }
            for value in object.values_mut() {
                rewrite_rebound_source(value, replacements);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
#[path = "packages_tests.rs"]
mod tests;
