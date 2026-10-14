//! Source-owned wire contracts for languages with dynamic JSON entry points.

use crate::errors::INVALID_REQUEST;
use runinator_models::{packages::PackageSchemaRequest, value::Value};
use runinator_platform::errors::SendableError;
use serde_json::{Value as Json, json};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn regenerate(
    request: &PackageSchemaRequest,
    family: &str,
    budget: &super::schema_budget::SchemaBudget,
    inferred: &[Json],
) -> Result<Value, SendableError> {
    let mut manifest = serde_json::to_value(&request.manifest).map_err(invalid)?;
    let old = manifest["exports"]
        .as_array()
        .ok_or_else(|| invalid("exports must be an array"))?
        .clone();
    let old_actions = manifest
        .pointer("/provider/actions")
        .and_then(Json::as_array)
        .cloned()
        .unwrap_or_default();
    let mut declarations = source_declarations(request, budget)?;
    if family == "rust" {
        let missing: Vec<_> = old
            .iter()
            .filter(|export| {
                !declarations.contains_key(export["name"].as_str().unwrap_or_default())
            })
            .cloned()
            .collect();
        for declaration in
            super::rust_source::infer(&request.sources, &missing, budget).map_err(invalid)?
        {
            let name = declaration["name"]
                .as_str()
                .ok_or_else(|| invalid("Rust export has no name"))?
                .to_owned();
            declarations.entry(name).or_insert(declaration);
        }
    }
    let mut native_names = BTreeSet::new();
    for declaration in inferred {
        let name = declaration["name"]
            .as_str()
            .ok_or_else(|| invalid("native export has no name"))?;
        if !native_names.insert(name) {
            return Err(invalid(format!("ambiguous native export {name}")));
        }
        declarations
            .entry(name.to_owned())
            .or_insert_with(|| declaration.clone());
    }
    if declarations.is_empty() {
        return Err(invalid(
            "no native signatures found; add concrete language types (JavaScript: JSDoc; Ruby: RBS) or an explicit wire contract for opaque JSON handlers; Bash and Perl have no native parameter/result types",
        ));
    }
    let mut exports = Vec::new();
    let mut actions = Vec::new();
    let mut handlers = BTreeSet::new();
    for (name, declaration) in declarations {
        budget.check().map_err(invalid)?;
        if !declaration.is_object()
            || declaration.as_object().unwrap().keys().any(|key| {
                ![
                    "name",
                    "handler",
                    "description",
                    "input",
                    "output",
                    "open_results",
                ]
                .contains(&key.as_str())
            })
        {
            return Err(invalid(format!(
                "{name}: unsupported source contract fields"
            )));
        }
        let previous = old.iter().find(|export| export["name"] == name);
        let mut export = previous.cloned().unwrap_or_else(|| json!({"name": name}));
        let handler = declaration
            .get("handler")
            .or_else(|| previous.and_then(|value| value.get("handler")))
            .and_then(Json::as_str)
            .ok_or_else(|| invalid(format!("{name}: new exports require a handler")))?;
        if !handlers.insert(handler.to_owned()) {
            return Err(invalid(format!("duplicate export handler {handler}")));
        }
        export["handler"] = handler.into();
        let input = fields(
            declaration
                .get("input")
                .ok_or_else(|| invalid(format!("{name}: input is required")))?,
            true,
        )
        .map_err(invalid)?;
        let output = fields(
            declaration
                .get("output")
                .ok_or_else(|| invalid(format!("{name}: output is required")))?,
            false,
        )
        .map_err(invalid)?;
        let previous_action = old_actions
            .iter()
            .find(|action| action["function_name"] == name);
        let mut action = previous_action.cloned().unwrap_or_else(|| json!({"function_name": name, "pure": false, "credential_scopes": [], "delivery_semantics": "at_least_once", "open_results": false}));
        let input = merge_fields(
            input,
            previous_action
                .and_then(|a| a.get("parameters"))
                .or_else(|| previous.and_then(|e| e.get("input"))),
            &["label", "description", "secret", "credential_injections"],
        );
        let output = merge_fields(
            output,
            previous_action
                .and_then(|a| a.get("results"))
                .or_else(|| previous.and_then(|e| e.get("output"))),
            &["label", "description"],
        );
        export["input"] = input.clone();
        export["output"] = output.clone();
        if let Some(open) = declaration.get("open_results") {
            if !open.is_boolean() {
                return Err(invalid(format!("{name}: open_results must be boolean")));
            }
            action["open_results"] = open.clone();
        }
        action["parameters"] = input;
        action["results"] = output;
        if let Some(description) = declaration.get("description") {
            export["description"] = description.clone();
            action["description"] = description.clone();
        }
        exports.push(export);
        actions.push(action);
    }
    manifest["exports"] = exports.into();
    if manifest.get("provider").is_none_or(Json::is_null) {
        let namespace = manifest["namespace"].as_str().filter(|s| !s.is_empty());
        let name = manifest["name"]
            .as_str()
            .ok_or_else(|| invalid("package name missing"))?;
        manifest["provider"] = json!({"name": format!("packages.{}{}", namespace.map(|s| format!("{s}.")).unwrap_or_default(), name), "metadata": {"credential_scopes": [], "execution_profile": "unsupported"}});
    }
    manifest["provider"]["actions"] = actions.into();
    Ok(manifest.into())
}

fn invalid(error: impl std::fmt::Display) -> SendableError {
    INVALID_REQUEST.error(format!("source schema: {error}"))
}

pub(super) fn source_declarations(
    request: &PackageSchemaRequest,
    budget: &super::schema_budget::SchemaBudget,
) -> Result<BTreeMap<String, Json>, SendableError> {
    let mut declarations = BTreeMap::new();
    for (path, text) in &request.sources {
        budget.check().map_err(invalid)?;
        for declaration in
            declarations_in(text).map_err(|error| invalid(format!("{path}: {error}")))?
        {
            let name = declaration
                .get("name")
                .and_then(Json::as_str)
                .ok_or_else(|| invalid("source contract requires name"))?
                .to_owned();
            if declarations.insert(name.clone(), declaration).is_some() {
                return Err(invalid(format!("duplicate source contract {name}")));
            }
        }
    }
    Ok(declarations)
}

fn comment(line: &str) -> Option<&str> {
    let line = line.trim_start();
    [
        "///", "//!", "//", "/*", "(*", "*>", "--", "#", ";", "%", "!", "'", "*",
    ]
    .into_iter()
    .find_map(|prefix| {
        line.strip_prefix(prefix).map(|text| {
            text.trim()
                .trim_end_matches("*/")
                .trim_end_matches("*)")
                .trim()
        })
    })
}

fn declarations_in(text: &str) -> Result<Vec<Json>, String> {
    let mut result = Vec::new();
    let mut block: Option<String> = None;
    for line in text.lines() {
        let Some(line) = comment(line) else {
            if block.is_some() {
                return Err("every contract block line must be a source comment".into());
            }
            continue;
        };
        if let Some(rest) = line.strip_prefix("@runinator ") {
            if block.is_some() {
                return Err("nested @runinator block".into());
            }
            result.push(
                serde_json::from_str(rest.trim_end_matches("*/").trim_end_matches("*)").trim())
                    .map_err(|e| e.to_string())?,
            );
        } else if line == "@runinator" {
            if block.replace(String::new()).is_some() {
                return Err("nested @runinator block".into());
            }
        } else if line.starts_with("@endruninator") {
            let contents = block.take().ok_or("unexpected @endruninator")?;
            result.push(serde_json::from_str(&contents).map_err(|e| e.to_string())?);
        } else if let Some(contents) = &mut block {
            contents.push_str(line);
            contents.push('\n');
        }
    }
    if block.is_some() {
        return Err("unterminated @runinator block".into());
    }
    Ok(result)
}

fn fields(value: &Json, input: bool) -> Result<Json, String> {
    if let Some(fields) = value.as_array() {
        // Complete native metadata is useful for JSON ABIs with ranges, files, and open records.
        let mut names = BTreeSet::new();
        for field in fields {
            let name = field
                .get("name")
                .and_then(Json::as_str)
                .filter(|name| !name.is_empty())
                .ok_or("each field requires a name")?;
            if !field.is_object() || field.get("type").is_none() || !names.insert(name) {
                return Err(format!(
                    "{name}: each field requires a unique name and type"
                ));
            }
        }
        return Ok(fields.clone().into());
    }
    let object = value
        .as_object()
        .ok_or("input/output must be a named type map or metadata array")?;
    let mut result = Vec::new();
    for (name, specification) in object {
        let optional = name.ends_with('?');
        let name = name.trim_end_matches('?');
        let mut field = json!({"name": name});
        let ty = if let Some(kind) = specification.as_str() {
            json!({"type": kind})
        } else if specification.get("type").is_some() {
            let mut ty = specification.clone();
            ty.as_object_mut().unwrap().remove("default");
            ty
        } else {
            return Err(format!("{name}: expected a native type"));
        };
        field["type"] = ty;
        if input {
            field["required"] = (!optional && specification.get("default").is_none()).into();
        }
        if let Some(default) = specification.get("default") {
            field["default_value"] = default.clone();
        }
        result.push(field);
    }
    Ok(result.into())
}

fn merge_fields(inferred: Json, previous: Option<&Json>, policy: &[&str]) -> Json {
    let previous = previous.and_then(Json::as_array);
    let mut fields = inferred.as_array().unwrap().clone();
    for field in &mut fields {
        if let Some(old) =
            previous.and_then(|items| items.iter().find(|old| old["name"] == field["name"]))
        {
            for key in policy {
                if (!field.as_object().unwrap().contains_key(*key)
                    || matches!(*key, "secret" | "credential_injections"))
                    && let Some(value) = old.get(*key)
                {
                    field[*key] = value.clone();
                }
            }
        }
    }
    fields.into()
}

#[cfg(test)]
#[path = "contracts_tests.rs"]
mod tests;
