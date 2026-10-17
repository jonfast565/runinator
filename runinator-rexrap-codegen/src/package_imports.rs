//! Source selectors derived from immutable executable bindings.

use runinator_models::{
    invocation::{CallableTarget, InvocationInstruction, InvocationModule, InvocationProgram},
    packages::PackageBinding,
    value::{Map, Value},
    workflows::{WorkflowGraph, WorkflowNodeKind},
};
use runinator_rexrap_syntax::errors::RexRapError;
use std::collections::{BTreeMap, BTreeSet};
use uuid::Uuid;

pub(crate) const WORKSPACE_CHECKPOINT_ALIAS: &str = "execution_workspace_checkpoint";

#[derive(Default)]
pub(crate) struct PackageImports {
    pub imports: Vec<Value>,
    aliases: BTreeMap<(Uuid, Uuid), String>,
    calls: BTreeMap<String, Vec<PackageBinding>>,
}

impl PackageImports {
    pub fn from_graph(graph: &WorkflowGraph) -> Result<Self, RexRapError> {
        let mut bindings = Vec::new();
        for node in &graph.nodes {
            for action in node.action.iter().chain(node.compensation.iter()) {
                if let Some(binding) = &action.package_binding {
                    bindings.push(binding.clone());
                }
            }
            if node.kind == WorkflowNodeKind::Invocation
                && let Some(value) = node.parameters.get("module")
            {
                let module: InvocationModule = value.decode().map_err(|error| {
                    RexRapError::lower(format!("invalid invocation module: {error}"))
                })?;
                collect_program(&module.entry, &mut bindings);
                for function in module.functions {
                    collect_program(&function.body, &mut bindings);
                }
            }
        }
        let checkpoint = graph
            .metadata
            .get("execution_packages")
            .and_then(|pins| pins.get("workspace.checkpoint"))
            .map(|value| {
                value.decode::<PackageBinding>().map_err(|error| {
                    RexRapError::lower(format!("invalid workspace checkpoint package: {error}"))
                })
            })
            .transpose()?;
        if let Some(binding) = &checkpoint {
            bindings.push(binding.clone());
        }
        let mut imports = graph
            .metadata
            .pointer("/rexrap/imports")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        for import in &imports {
            if !matches!(
                import.get("kind").and_then(Value::as_str),
                Some("packages" | "workflow" | "settings")
            ) || import.get("path").and_then(Value::as_str).is_none()
                || import.get("alias").and_then(Value::as_str).is_none()
                || import
                    .get("revision")
                    .is_some_and(|revision| revision.as_i64().is_none())
                || import.get("selector").is_some_and(|selector| {
                    selector.as_str() != Some(runinator_models::artifacts::RevisionSelector::LATEST)
                })
            {
                return Err(RexRapError::lower("retained resource import is invalid"));
            }
        }
        if let Some(checkpoint) = &checkpoint {
            let path = checkpoint.package_path();
            if let Some(existing) = imports.iter().find(|import| {
                import.get("alias").and_then(Value::as_str) == Some(WORKSPACE_CHECKPOINT_ALIAS)
            }) {
                if existing.get("kind").and_then(Value::as_str) != Some("packages")
                    || existing.get("path").and_then(Value::as_str) != Some(path.as_str())
                    || existing.get("revision").and_then(Value::as_i64) != Some(checkpoint.version)
                {
                    return Err(RexRapError::lower(
                        "execution_workspace_checkpoint is reserved for the pinned workspace checkpoint package",
                    ));
                }
            } else {
                imports.push(package_import(
                    &path,
                    WORKSPACE_CHECKPOINT_ALIAS,
                    checkpoint.version,
                ));
            }
        }
        let mut aliases = BTreeMap::new();
        let mut claimed: BTreeSet<String> = imports
            .iter()
            .filter_map(|import| {
                import
                    .get("alias")
                    .and_then(Value::as_str)
                    .map(str::to_owned)
            })
            .collect();
        let mut releases = BTreeMap::<(Uuid, Uuid), &PackageBinding>::new();
        for binding in &bindings {
            releases.insert((binding.package_id, binding.version_id), binding);
        }
        for (key, binding) in releases {
            let path = binding.package_path();
            let existing = imports.iter_mut().find(|import| {
                import.get("kind").and_then(Value::as_str) == Some("packages")
                    && import.get("path").and_then(Value::as_str) == Some(path.as_str())
                    && import
                        .get("revision")
                        .and_then(Value::as_i64)
                        .is_none_or(|revision| revision == binding.version)
            });
            let alias = if let Some(import) = existing {
                import
                    .as_object_mut()
                    .ok_or_else(|| RexRapError::lower("package import must be an object"))?
                    .insert("revision".into(), Value::from(binding.version));
                import
                    .get("alias")
                    .and_then(Value::as_str)
                    .ok_or_else(|| RexRapError::lower("package import requires an alias"))?
                    .to_owned()
            } else {
                let base = binding
                    .authoring_provider
                    .as_deref()
                    .filter(|name| !name.contains('.'))
                    .unwrap_or(&binding.package_name);
                let base: String = base
                    .chars()
                    .map(|character| {
                        if character.is_ascii_alphanumeric() || character == '_' {
                            character
                        } else {
                            '_'
                        }
                    })
                    .collect();
                let base = format!("package_{base}_v{}", binding.version);
                let mut alias = base.clone();
                let mut suffix = 2;
                while claimed.contains(&alias) {
                    alias = format!("{base}_{suffix}");
                    suffix += 1;
                }
                imports.push(package_import(&path, &alias, binding.version));
                claimed.insert(alias.clone());
                alias
            };
            aliases.insert(key, alias);
        }
        // Unused authored functions still round-trip even when no invocation node embeds them.
        // Their lowered selectors already carry a revision; never infer one from an alias here.
        let mut source_releases = BTreeSet::new();
        if let Some(functions) = graph.metadata.get("functions").and_then(Value::as_array) {
            for function in functions {
                for key in ["body", "program"] {
                    if let Some(source) = function.get(key) {
                        collect_source_releases(source, &mut source_releases);
                    }
                }
            }
        }
        for (path, revision) in source_releases {
            if imports.iter().any(|import| {
                import.get("kind").and_then(Value::as_str) == Some("packages")
                    && import.get("path").and_then(Value::as_str) == Some(path.as_str())
                    && import.get("revision").and_then(Value::as_i64) == Some(revision)
            }) {
                continue;
            }
            let name = path.rsplit('.').next().unwrap_or(&path);
            let base = format!("package_{}_v{revision}", name.replace('-', "_"));
            let mut alias = base.clone();
            let mut suffix = 2;
            while claimed.contains(&alias) {
                alias = format!("{base}_{suffix}");
                suffix += 1;
            }
            claimed.insert(alias.clone());
            imports.push(package_import(&path, &alias, revision));
        }
        let mut calls = BTreeMap::<String, Vec<PackageBinding>>::new();
        for binding in bindings {
            for name in [
                format!(
                    "{}@{}.{}",
                    binding.canonical_provider_name(),
                    binding.version,
                    binding.export_name
                ),
                format!(
                    "{}.{}",
                    binding.canonical_provider_name(),
                    binding.export_name
                ),
                binding.call_path(),
            ] {
                let entries = calls.entry(name).or_default();
                if !entries.iter().any(|entry| {
                    entry.version_id == binding.version_id && entry.export_id == binding.export_id
                }) {
                    entries.push(binding.clone());
                }
            }
        }
        Ok(Self {
            imports,
            aliases,
            calls,
        })
    }

    pub fn alias(&self, binding: &PackageBinding) -> Result<&str, RexRapError> {
        self.aliases
            .get(&(binding.package_id, binding.version_id))
            .map(String::as_str)
            .ok_or_else(|| RexRapError::lower("package binding has no source import"))
    }

    pub fn render_call(&self, name: &str) -> Result<Option<String>, RexRapError> {
        let Some(entries) = self.calls.get(name) else {
            if let Some((path, revision, export)) = exact_source_selector(name)
                && let Some(import) = self.imports.iter().find(|import| {
                    import.get("kind").and_then(Value::as_str) == Some("packages")
                        && import.get("path").and_then(Value::as_str) == Some(path)
                        && import.get("revision").and_then(Value::as_i64) == Some(revision)
                })
                && let Some(alias) = import.get("alias").and_then(Value::as_str)
            {
                return Ok(Some(format!("{alias}.{export}")));
            }
            return Ok(None);
        };
        let [binding] = entries.as_slice() else {
            return Err(RexRapError::lower(format!(
                "source call '{name}' does not identify one immutable package release"
            )));
        };
        Ok(Some(format!(
            "{}.{}",
            self.alias(binding)?,
            binding.export_name
        )))
    }

    pub fn rewrite_source(&self, value: &mut Value) -> Result<(), RexRapError> {
        match value {
            Value::Array(values) => {
                for value in values {
                    self.rewrite_source(value)?;
                }
            }
            Value::Object(object) => {
                if object.contains_key("$literal") {
                    return Ok(());
                }
                if let Some(name) = object
                    .get("$call")
                    .and_then(Value::as_str)
                    .map(str::to_owned)
                    && let Some(entries) = self.calls.get(&name)
                {
                    let [binding] = entries.as_slice() else {
                        return Err(RexRapError::lower(format!(
                            "source call '{name}' has ambiguous package releases"
                        )));
                    };
                    object.insert(
                        "$call".into(),
                        Value::String(format!(
                            "{}@{}.{}",
                            binding.canonical_provider_name(),
                            binding.version,
                            binding.export_name
                        )),
                    );
                }
                for value in object.values_mut() {
                    self.rewrite_source(value)?;
                }
            }
            _ => {}
        }
        Ok(())
    }
}

fn package_import(path: &str, alias: &str, revision: i64) -> Value {
    runinator_models::json!({"kind":"packages","path":path,"alias":alias,"revision":revision})
}

fn exact_source_selector(name: &str) -> Option<(&str, i64, &str)> {
    let (provider, export) = name.rsplit_once('.')?;
    let (path, revision) = provider
        .strip_prefix(runinator_models::packages::PACKAGES_NAMESPACE_PREFIX)?
        .rsplit_once('@')?;
    Some((path, revision.parse().ok()?, export))
}

fn collect_source_releases(value: &Value, releases: &mut BTreeSet<(String, i64)>) {
    match value {
        Value::Array(values) => {
            for value in values {
                collect_source_releases(value, releases);
            }
        }
        Value::Object(object) => {
            if object.contains_key("$literal") || object.contains_key("$ref") {
                return;
            }
            if let Some((path, revision, _)) = object
                .get("$call")
                .and_then(Value::as_str)
                .and_then(exact_source_selector)
            {
                releases.insert((path.to_owned(), revision));
            }
            for value in object.values() {
                collect_source_releases(value, releases);
            }
        }
        _ => {}
    }
}

fn collect_program(program: &InvocationProgram, bindings: &mut Vec<PackageBinding>) {
    for instruction in &program.instructions {
        match instruction {
            InvocationInstruction::Call {
                target: CallableTarget::Packaged { binding },
                ..
            } => bindings.push(binding.clone()),
            InvocationInstruction::Closure { body, .. } => collect_program(body, bindings),
            _ => {}
        }
    }
}

pub fn normalize_package_imports(graph: &mut WorkflowGraph) -> Result<(), RexRapError> {
    let imports = PackageImports::from_graph(graph)?;
    for node in &mut graph.nodes {
        if node.kind == WorkflowNodeKind::Invocation
            && let Some(source) = node.parameters.as_value().get("source")
        {
            let mut source = source.clone();
            if let Some(module) = node.parameters.get("module") {
                let module: InvocationModule = module.decode().map_err(|error| {
                    RexRapError::lower(format!("invalid invocation module: {error}"))
                })?;
                runinator_compute::canonicalize_package_call_source(&mut source, &module.entry)
                    .map_err(|error| RexRapError::lower(error.to_string()))?;
            }
            imports.rewrite_source(&mut source)?;
            let mut parameters = node.parameters.as_value().clone();
            parameters
                .as_object_mut()
                .ok_or_else(|| RexRapError::lower("invocation parameters must be an object"))?
                .insert("source".into(), source);
            node.parameters = runinator_models::workflows::WorkflowObject::from_value(parameters)
                .map_err(RexRapError::lower)?;
        }
    }
    if let Some(functions) = graph
        .metadata
        .get_mut("functions")
        .and_then(Value::as_array_mut)
    {
        for function in functions {
            let Some(name) = function
                .get("name")
                .and_then(Value::as_str)
                .map(str::to_owned)
            else {
                continue;
            };
            let program = graph
                .nodes
                .iter()
                .filter(|node| node.kind == WorkflowNodeKind::Invocation)
                .filter_map(|node| node.parameters.get("module"))
                .map(|value| {
                    value.decode::<InvocationModule>().map_err(|error| {
                        RexRapError::lower(format!("invalid invocation module: {error}"))
                    })
                })
                .collect::<Result<Vec<_>, _>>()?
                .into_iter()
                .find_map(|module| {
                    module
                        .functions
                        .into_iter()
                        .find(|function| function.name == name)
                        .map(|function| function.body)
                });
            if let Some(program) = program {
                for key in ["body", "program"] {
                    if let Some(source) = function.get_mut(key) {
                        runinator_compute::canonicalize_package_call_source(source, &program)
                            .map_err(|error| RexRapError::lower(error.to_string()))?;
                        imports.rewrite_source(source)?;
                    }
                }
            }
        }
    }
    if imports.imports.is_empty() {
        return Ok(());
    }
    if graph.metadata.is_null() {
        graph.metadata = Value::Object(Map::new());
    }
    let metadata = graph
        .metadata
        .as_object_mut()
        .ok_or_else(|| RexRapError::lower("workflow metadata must be an object"))?;
    let rexrap = metadata
        .entry("rexrap")
        .or_insert_with(|| Value::Object(Map::new()));
    rexrap
        .as_object_mut()
        .ok_or_else(|| RexRapError::lower("workflow rexrap metadata must be an object"))?
        .insert("imports".into(), Value::Array(imports.imports));
    Ok(())
}
