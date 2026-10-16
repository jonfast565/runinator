//! One-time executable-data upgrade, run before dispatchers and workers start.

use std::collections::{BTreeMap, BTreeSet};

use runinator_models::packages::{
    PackageBinding, PackageCatalogEntry, PackageExportImplementation,
};
use runinator_platform::errors::SendableError;
use serde_json::{Map, Value};

pub(super) struct PackageCutover {
    bindings: BTreeMap<(String, String), PackageBinding>,
    input_names: BTreeMap<(String, String), Vec<String>>,
    pub(super) export_inputs: BTreeMap<uuid::Uuid, Vec<String>>,
    pub(super) digests: BTreeMap<String, String>,
    /// built-in `std.code` exports from before inline execution; their pins are retired.
    legacy_std_code: BTreeSet<uuid::Uuid>,
    /// the newest built-in `inline_code` `std.code` export, which every retired pin moves to.
    std_code: Option<PackageBinding>,
}

impl PackageCutover {
    pub(super) fn new(catalog: &[PackageCatalogEntry]) -> Self {
        let mut bindings = BTreeMap::<_, PackageBinding>::new();
        let mut input_names = BTreeMap::new();
        for entry in catalog.iter().filter(|entry| {
            entry.provider.is_some() && entry.namespace.as_deref() == Some("runinator.builtin")
        }) {
            let key = (entry.provider_name(), entry.export_name.clone());
            // Existing native calls select the installed baseline, never a mutable promotion.
            if bindings
                .get(&key)
                .is_none_or(|binding| entry.version < binding.version)
            {
                input_names.insert(
                    key.clone(),
                    entry
                        .input
                        .iter()
                        .map(|parameter| parameter.name.clone())
                        .collect(),
                );
                bindings.insert(key, entry.binding());
            }
        }
        // `std.code` is an ordinary inline_code export. Releases that still executed it through a
        // handler wrapper are retired, so even an unbound call selects the newest inline release.
        let mut legacy_std_code = BTreeSet::new();
        let mut std_code: Option<PackageBinding> = None;
        for entry in catalog.iter().filter(|entry| {
            entry.namespace.as_deref() == Some("runinator.builtin")
                && entry.package_name == "std"
                && entry.export_name == "code"
        }) {
            if entry.implementation != PackageExportImplementation::InlineCode {
                legacy_std_code.insert(entry.export_id);
            } else if std_code
                .as_ref()
                .is_none_or(|binding| entry.version > binding.version)
            {
                std_code = Some(entry.binding());
            }
        }
        if let Some(binding) = &std_code {
            bindings.insert(("std".into(), "code".into()), binding.clone());
        }
        Self {
            bindings,
            input_names,
            export_inputs: catalog
                .iter()
                .map(|entry| {
                    (
                        entry.export_id,
                        entry
                            .input
                            .iter()
                            .map(|parameter| parameter.name.clone())
                            .collect(),
                    )
                })
                .collect(),
            digests: BTreeMap::new(),
            legacy_std_code,
            std_code,
        }
    }

    pub(super) fn rewrite(&self, value: &mut Value) -> Result<(), SendableError> {
        self.rewrite_value(value)?;
        self.rebind_legacy_std_code(value)
    }

    /// Move every retired `std.code` pin to the inline release. A binding is matched by its exact
    /// export id, so it is found wherever it is stored (actions, packaged invocation targets,
    /// retained metadata) without guessing at user-owned data.
    fn rebind_legacy_std_code(&self, value: &mut Value) -> Result<(), SendableError> {
        if self.legacy_std_code.is_empty() {
            return Ok(());
        }
        match value {
            Value::Array(values) => {
                for value in values {
                    self.rebind_legacy_std_code(value)?;
                }
            }
            Value::Object(object) => {
                let legacy = object.contains_key("version_id")
                    && object
                        .get("export_id")
                        .and_then(Value::as_str)
                        .and_then(|id| uuid::Uuid::parse_str(id).ok())
                        .is_some_and(|id| self.legacy_std_code.contains(&id));
                if legacy {
                    let binding = self.std_code.as_ref().ok_or_else(|| {
                        invalid("legacy std.code pins require an installed inline_code std release")
                    })?;
                    *value = serde_json::to_value(binding)?;
                    return Ok(());
                }
                for value in object.values_mut() {
                    self.rebind_legacy_std_code(value)?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn rewrite_value(&self, value: &mut Value) -> Result<(), SendableError> {
        match value {
            Value::Array(values) => {
                for value in values {
                    self.rewrite_value(value)?;
                }
            }
            Value::Object(object) => {
                self.rewrite_instruction_arguments(object)?;
                if object.get("kind").and_then(Value::as_str) == Some("function_package")
                    && object
                        .get("id")
                        .and_then(Value::as_str)
                        .is_some_and(|id| uuid::Uuid::parse_str(id).is_ok())
                {
                    object.insert("kind".into(), Value::String("code_package".into()));
                }
                if object.contains_key("nodes") {
                    if let Some(functions) = object
                        .get_mut("metadata")
                        .and_then(|metadata| metadata.get_mut("functions"))
                        .and_then(Value::as_array_mut)
                    {
                        for function in functions {
                            for field in ["body", "program"] {
                                if let Some(source) = function.get_mut(field) {
                                    Self::rewrite_source_calls(source);
                                }
                            }
                        }
                    }
                    if let Some(metadata) =
                        object.get_mut("metadata").and_then(Value::as_object_mut)
                        && metadata.get("managed_by").and_then(Value::as_str) == Some("functions")
                    {
                        metadata.insert("managed_by".into(), Value::String("packages".into()));
                        if metadata.get("namespace").and_then(Value::as_str) == Some("functions") {
                            metadata.insert("namespace".into(), Value::String("packages".into()));
                        }
                        if let Some(package) = metadata.remove("function") {
                            metadata.insert("package".into(), package);
                        }
                    }
                    if let Some(imports) = object
                        .get_mut("metadata")
                        .and_then(|metadata| metadata.pointer_mut("/rexrap/imports"))
                        .and_then(Value::as_array_mut)
                    {
                        for import in imports {
                            if import.get("kind").and_then(Value::as_str) == Some("functions") {
                                import
                                    .as_object_mut()
                                    .ok_or_else(|| invalid("invalid retained package import"))?
                                    .insert("kind".into(), Value::String("packages".into()));
                            }
                        }
                    }
                    if let Some(metadata) =
                        object.get_mut("metadata").and_then(Value::as_object_mut)
                        && metadata.contains_key("workspace")
                    {
                        let pins = metadata
                            .entry("execution_packages")
                            .or_insert_with(|| Value::Object(Map::new()));
                        let pins = pins.as_object_mut().ok_or_else(|| {
                            invalid("stored execution_packages must be an object")
                        })?;
                        if !pins.contains_key("workspace.checkpoint") {
                            let binding = self.bindings.get(&("workspace".into(), "checkpoint".into())).ok_or_else(|| invalid("workspace checkpoint baseline must be installed before package upgrade"))?;
                            pins.insert(
                                "workspace.checkpoint".into(),
                                serde_json::to_value(binding)?,
                            );
                        }
                    }
                    if let Some(references) = object
                        .get_mut("metadata")
                        .and_then(|metadata| metadata.get_mut("artifact_refs"))
                    {
                        if let Some(references) = references.as_object_mut()
                            && let Some(functions) = references.remove("functions")
                        {
                            if references.contains_key("packages") {
                                return Err(invalid(
                                    "stored artifact references contain both functions and packages",
                                ));
                            }
                            references.insert("packages".into(), functions);
                        }
                        self.rewrite_value(references)?;
                    }
                }
                if let Some(config) = object
                    .get_mut("locals")
                    .and_then(Value::as_object_mut)
                    .and_then(|locals| locals.get_mut("config"))
                {
                    Self::rewrite_foreign_config(config)?;
                }
                if object.get("kind").and_then(Value::as_str) == Some("invocation")
                    && let Some(parameters) =
                        object.get_mut("parameters").and_then(Value::as_object_mut)
                {
                    if let Some(module) = parameters.get_mut("module") {
                        self.rewrite_value(module)?;
                    }
                    if let Some(source) = parameters.get_mut("source") {
                        Self::rewrite_source_calls(source);
                    }
                }
                if object.contains_key("provider") && object.contains_key("function") {
                    self.rewrite_call(object)?;
                }
                if object.get("kind").and_then(Value::as_str) == Some("packaged") {
                    // Existing packaged invocation targets already carry immutable identities.
                    return Ok(());
                }
                if object.get("kind").and_then(Value::as_str) == Some("labels")
                    && let Some(selector) =
                        object.get_mut("selector").and_then(Value::as_object_mut)
                    && selector.get("runner").and_then(Value::as_str) == Some("functions")
                {
                    selector.insert("runner".into(), Value::String("packages".into()));
                }
                let is_action = object.contains_key("package_binding")
                    || object.get("type").and_then(Value::as_str) == Some("action");
                for (key, value) in object.iter_mut() {
                    // Arguments, results, metadata and constant values are user-owned data. They
                    // may legitimately contain the old field names or provider-looking objects.
                    if matches!(
                        key.as_str(),
                        "parameters"
                            | "params"
                            | "metadata"
                            | "result"
                            | "results"
                            | "result_json"
                            | "output"
                            | "stack"
                            | "locals"
                            | "input"
                            | "args"
                            | "recorded"
                            | "value"
                    ) || (is_action && matches!(key.as_str(), "input" | "configuration"))
                    {
                        continue;
                    }
                    if matches!(key.as_str(), "workflow_revision_digest" | "revision_digest") {
                        if let Some(new) = value.as_str().and_then(|old| self.digests.get(old)) {
                            *value = Value::String(new.clone());
                        }
                        continue;
                    }
                    if key == "revision_pin" {
                        if let Some(pin) = value.as_object_mut()
                            && let Some(new) = pin
                                .get("digest")
                                .and_then(Value::as_str)
                                .and_then(|old| self.digests.get(old))
                        {
                            pin.insert("digest".into(), Value::String(new.clone()));
                        }
                        continue;
                    }
                    self.rewrite_value(value)?;
                }
                if object.contains_key("nodes") {
                    self.canonicalize_graph_sources(object)?;
                }
                if object
                    .get("request")
                    .and_then(|request| request.get("provider"))
                    .and_then(Value::as_str)
                    == Some("packages")
                    && let Some(labels) = object["request"]
                        .get("required_labels")
                        .and_then(Value::as_object)
                        .cloned()
                    && let Some(target) = object.get_mut("target").and_then(Value::as_object_mut)
                {
                    match target.get("kind").and_then(Value::as_str) {
                        Some("any") if !labels.is_empty() => {
                            target.clear();
                            target.insert("kind".into(), Value::String("labels".into()));
                            target.insert("selector".into(), Value::Object(labels));
                        }
                        Some("labels") => {
                            if let Some(selector) =
                                target.get_mut("selector").and_then(Value::as_object_mut)
                            {
                                for (key, value) in labels {
                                    selector.entry(key).or_insert(value);
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn rewrite_source_calls(value: &mut Value) {
        match value {
            Value::Array(values) => {
                for value in values {
                    Self::rewrite_source_calls(value);
                }
            }
            Value::Object(object) => {
                if object.contains_key("$literal") {
                    return;
                }
                if let Some(call) = object.get_mut("$call")
                    && let Some(name) = call
                        .as_str()
                        .and_then(|name| name.strip_prefix("functions."))
                {
                    *call = Value::String(format!("packages.{name}"));
                }
                for value in object.values_mut() {
                    Self::rewrite_source_calls(value);
                }
            }
            _ => {}
        }
    }

    fn canonicalize_graph_sources(
        &self,
        graph: &mut Map<String, Value>,
    ) -> Result<(), SendableError> {
        let mut functions = BTreeMap::new();
        if let Some(nodes) = graph.get_mut("nodes").and_then(Value::as_array_mut) {
            for node in nodes {
                if node.get("kind").and_then(Value::as_str) != Some("invocation") {
                    continue;
                }
                let Some(parameters) = node.get_mut("parameters").and_then(Value::as_object_mut)
                else {
                    continue;
                };
                let Some(module) = parameters.get("module") else {
                    continue;
                };
                let module: runinator_models::invocation::InvocationModule =
                    serde_json::from_value(module.clone()).map_err(|error| {
                        invalid(format!("invalid retained invocation module: {error}"))
                    })?;
                if let Some(source) = parameters.get_mut("source") {
                    Self::canonicalize_source(source, &module.entry)?;
                }
                for function in module.functions {
                    functions.entry(function.name).or_insert(function.body);
                }
            }
        }
        if let Some(entries) = graph
            .get_mut("metadata")
            .and_then(|metadata| metadata.get_mut("functions"))
            .and_then(Value::as_array_mut)
        {
            let locals: std::collections::BTreeSet<String> = entries
                .iter()
                .filter_map(|entry| entry.get("name").and_then(Value::as_str))
                .map(str::to_owned)
                .collect();
            for function in entries {
                let program = function
                    .get("name")
                    .and_then(Value::as_str)
                    .and_then(|name| functions.get(name));
                for field in ["body", "program"] {
                    if let Some(source) = function.get_mut(field) {
                        if let Some(program) = program {
                            Self::canonicalize_source(source, program)?;
                        } else {
                            self.canonicalize_unused_std_source(source, &locals)?;
                        }
                    }
                }
            }
        }
        Ok(())
    }

    fn canonicalize_unused_std_source(
        &self,
        source: &mut Value,
        locals: &std::collections::BTreeSet<String>,
    ) -> Result<(), SendableError> {
        match source {
            Value::Array(values) => {
                for value in values {
                    self.canonicalize_unused_std_source(value, locals)?;
                }
            }
            Value::Object(object) => {
                if object.contains_key("$literal") || object.contains_key("$ref") {
                    return Ok(());
                }
                for value in object.values_mut() {
                    self.canonicalize_unused_std_source(value, locals)?;
                }
                let Some(name) = object
                    .get("$call")
                    .and_then(Value::as_str)
                    .map(str::to_owned)
                else {
                    return Ok(());
                };
                if locals.contains(&name) {
                    return Ok(());
                }
                let function = name.strip_prefix("std.").unwrap_or(&name);
                if runinator_compute::intrinsic_effect(function)
                    != runinator_models::invocation::EffectClass::Durable
                {
                    return Ok(());
                }
                let argc = object
                    .get("args")
                    .and_then(Value::as_array)
                    .map_or(0, Vec::len);
                let mut instruction = serde_json::json!({"op":"call","target":{"kind":"intrinsic","name":function},"argc":argc,"names":object.get("names").cloned().unwrap_or_else(||serde_json::json!([]))});
                self.rewrite_value(&mut instruction)?;
                let instruction = serde_json::from_value(instruction)?;
                Self::canonicalize_source(
                    source,
                    &runinator_models::invocation::InvocationProgram::new(vec![instruction]),
                )?;
            }
            _ => {}
        }
        Ok(())
    }

    fn canonicalize_source(
        source: &mut Value,
        program: &runinator_models::invocation::InvocationProgram,
    ) -> Result<(), SendableError> {
        let mut value: runinator_models::value::Value = serde_json::from_value(source.clone())?;
        runinator_compute::canonicalize_package_call_source(&mut value, program)
            .map_err(|error| invalid(error.to_string()))?;
        *source = serde_json::to_value(value)?;
        Ok(())
    }

    fn rewrite_instruction_arguments(
        &self,
        object: &mut Map<String, Value>,
    ) -> Result<(), SendableError> {
        if object.get("op").and_then(Value::as_str) != Some("call") {
            return Ok(());
        }
        let Some(target) = object.get("target").and_then(Value::as_object) else {
            return Ok(());
        };
        let intrinsic = target.get("kind").and_then(Value::as_str) == Some("intrinsic");
        let packaged = target.get("kind").and_then(Value::as_str) == Some("packaged");
        let export_id = target
            .get("binding")
            .and_then(|binding| binding.get("export_id"))
            .and_then(Value::as_str)
            .and_then(|id| uuid::Uuid::parse_str(id).ok());
        let key = if intrinsic {
            let name = target.get("name").and_then(Value::as_str).unwrap_or("");
            if runinator_compute::intrinsic_effect(name)
                != runinator_models::invocation::EffectClass::Durable
            {
                return Ok(());
            }
            ("std".to_owned(), name.to_owned())
        } else if target.get("kind").and_then(Value::as_str) == Some("provider") {
            (
                target
                    .get("provider")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned(),
                target
                    .get("function")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned(),
            )
        } else if packaged {
            (String::new(), String::new())
        } else {
            return Ok(());
        };
        let parameters = if packaged {
            export_id.and_then(|id| self.export_inputs.get(&id))
        } else {
            self.input_names.get(&key)
        };
        let Some(parameters) = parameters else {
            if packaged {
                return Err(invalid(
                    "stored packaged call has no immutable export schema",
                ));
            }
            if intrinsic {
                return Err(invalid(
                    "durable std intrinsic baseline must be installed before package upgrade",
                ));
            }
            return Ok(());
        };
        let argc = object.get("argc").and_then(Value::as_u64).unwrap_or(0) as usize;
        let names = object
            .get("names")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let positional = argc
            .checked_sub(names.len())
            .ok_or_else(|| invalid("stored call has more argument names than values"))?;
        if positional > parameters.len() {
            return Err(invalid(
                "stored native call has more positional arguments than its baseline schema",
            ));
        }
        let mut mapped: Vec<Value> = parameters[..positional]
            .iter()
            .cloned()
            .map(Value::String)
            .collect();
        for name in names {
            let label = name
                .as_str()
                .ok_or_else(|| invalid("stored call argument name must be a string"))?;
            if !parameters.iter().any(|parameter| parameter == label) || mapped.contains(&name) {
                return Err(invalid(
                    "stored call has an unknown or duplicate argument name",
                ));
            }
            mapped.push(name);
        }
        object.insert("names".into(), Value::Array(mapped));
        if intrinsic {
            object.insert(
                "target".into(),
                serde_json::json!({"kind":"packaged","binding":self.bindings[&key]}),
            );
        }
        Ok(())
    }

    fn rewrite_call(&self, object: &mut Map<String, Value>) -> Result<(), SendableError> {
        let provider = object
            .get("provider")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        let function = object
            .get("function")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        let callable = object.get("kind").and_then(Value::as_str) == Some("provider");
        if callable {
            if let Some(binding) = self.bindings.get(&(provider.clone(), function)) {
                object.clear();
                object.insert("kind".into(), Value::String("packaged".into()));
                object.insert("binding".into(), serde_json::to_value(binding)?);
            } else if provider == "functions" || provider.starts_with("functions.") {
                return Err(invalid(
                    "legacy function call has no immutable package binding; republish its workflow before upgrading",
                ));
            }
            return Ok(());
        }
        let std_code = (provider == "std" && function == "code")
            || object
                .get("package_binding")
                .or_else(|| object.get("function_binding"))
                .is_some_and(|binding| {
                    binding.get("authoring_provider").and_then(Value::as_str) == Some("std")
                        && binding.get("export_name").and_then(Value::as_str) == Some("code")
                });
        if std_code {
            let input_key = if object.contains_key("configuration") {
                "configuration"
            } else {
                "input"
            };
            if let Some(input) = object.get_mut(input_key) {
                let direct = provider == "std" || input.get("input").is_none();
                let authored = if direct { input } else { &mut input["input"] };
                Self::rewrite_code_input(authored)?;
            }
        }
        if let Some(binding) = object.remove("function_binding") {
            if object.contains_key("package_binding") {
                return Err(invalid(
                    "stored call contains both function_binding and package_binding",
                ));
            }
            object.insert("package_binding".into(), binding);
        }
        if object
            .get("package_binding")
            .is_some_and(|binding| !binding.is_null())
        {
            if provider == "functions" || provider.starts_with("functions.") {
                object.insert("provider".into(), Value::String("packages".into()));
                object.insert("function".into(), Value::String("invoke".into()));
            }
            rewrite_runner_label(object);
            return Ok(());
        }
        if provider == "functions" || provider.starts_with("functions.") {
            return Err(invalid(
                "legacy function action has no immutable package binding; republish its workflow before upgrading",
            ));
        }
        let Some(binding) = self.bindings.get(&(provider, function)) else {
            return Ok(());
        };
        let input_key = if object.contains_key("configuration") {
            "configuration"
        } else {
            "input"
        };
        let input = object
            .remove(input_key)
            .unwrap_or_else(|| Value::Object(Map::new()));
        object.insert(input_key.into(), serde_json::json!({ "input": input }));
        object.insert("provider".into(), Value::String("packages".into()));
        object.insert("function".into(), Value::String("invoke".into()));
        object.insert("package_binding".into(), serde_json::to_value(binding)?);
        rewrite_runner_label(object);
        Ok(())
    }

    /// Old manifests and their separately stored runtime must migrate together.
    pub(super) fn rewrite_runtime(value: &mut Value) -> Result<(), SendableError> {
        Self::rewrite_runtime_shell(value, "sh")
    }

    fn rewrite_runtime_shell(value: &mut Value, shell: &str) -> Result<(), SendableError> {
        let Some(object) = value.as_object_mut() else {
            return Err(invalid("stored package runtime must be an object"));
        };
        let Some(script) = object.remove("setup_script") else {
            return Ok(());
        };
        if script.is_null() {
            return Ok(());
        }
        let script = script
            .as_str()
            .ok_or_else(|| invalid("stored runtime setup_script must be text"))?;
        if script.trim().is_empty() {
            return Ok(());
        }
        let commands = object
            .entry("prepare")
            .or_insert_with(|| Value::Array(Vec::new()));
        let commands = commands
            .as_array_mut()
            .ok_or_else(|| invalid("stored runtime prepare must be an array"))?;
        commands.insert(0, serde_json::json!([shell, "-eu", "-c", script]));
        Ok(())
    }

    fn rewrite_code_input(value: &mut Value) -> Result<(), SendableError> {
        if let Some(runtime) = value.get_mut("runtime") {
            Self::rewrite_runtime_shell(runtime, "bash")?;
        }
        if let Some(config) = value
            .get_mut("context")
            .and_then(|context| context.get_mut("config"))
        {
            Self::rewrite_foreign_config(config)?;
        }
        Ok(())
    }

    fn rewrite_foreign_config(config: &mut Value) -> Result<(), SendableError> {
        let Some(languages) = config
            .get_mut("foreign_languages")
            .and_then(Value::as_object_mut)
        else {
            return Ok(());
        };
        for runtime in languages.values_mut() {
            Self::rewrite_runtime_shell(runtime, "bash")?;
        }
        Ok(())
    }

    pub(super) fn rewrite_runtime_setting(document: &mut Value) -> Result<(), SendableError> {
        if document.get("schema").is_some() && document.get("value").is_some() {
            Self::rewrite_runtime_shell(&mut document["value"], "bash")?;
            if let Some(properties) = document["schema"]
                .get_mut("properties")
                .and_then(Value::as_object_mut)
                && properties.remove("setup_script").is_some()
            {
                properties.insert("prepare".into(), serde_json::json!({"type":"array", "items":{"type":"array", "items":{"type":"string"}}}));
            }
            if let Some(required) = document["schema"]
                .get_mut("required")
                .and_then(Value::as_array_mut)
            {
                required.retain(|name| name.as_str() != Some("setup_script"));
            }
            return Ok(());
        }
        // Headerless JSON config values are explicitly converted during this upgrade too.
        Self::rewrite_runtime_shell(document, "bash")
    }

    pub(super) fn dependencies(value: &Value, dependencies: &mut Vec<String>) {
        match value {
            Value::Array(values) => {
                for value in values {
                    Self::dependencies(value, dependencies);
                }
            }
            Value::Object(object) => {
                for (key, value) in object {
                    if matches!(key.as_str(), "workflow_revision_digest" | "revision_digest") {
                        if let Some(digest) = value.as_str() {
                            dependencies.push(digest.to_owned());
                        }
                    } else if key == "revision_pin" {
                        if let Some(digest) = value.get("digest").and_then(Value::as_str) {
                            dependencies.push(digest.to_owned());
                        }
                    } else if !matches!(
                        key.as_str(),
                        "input"
                            | "parameters"
                            | "metadata"
                            | "params"
                            | "value"
                            | "stack"
                            | "locals"
                    ) {
                        Self::dependencies(value, dependencies);
                    }
                }
            }
            _ => {}
        }
    }
}

fn rewrite_runner_label(object: &mut Map<String, Value>) {
    if let Some(labels) = object
        .entry("required_labels")
        .or_insert_with(|| Value::Object(Map::new()))
        .as_object_mut()
    {
        if labels.get("runner").and_then(Value::as_str) == Some("functions") {
            labels.insert("runner".into(), Value::String("packages".into()));
        }
        labels
            .entry("runner")
            .or_insert_with(|| Value::String("packages".into()));
    }
}

pub(super) fn invalid(message: impl Into<String>) -> SendableError {
    crate::errors::PACKAGE_CUTOVER_INVALID_STATE.error(message.into())
}

#[cfg(test)]
#[path = "package_cutover_tests.rs"]
mod tests;
