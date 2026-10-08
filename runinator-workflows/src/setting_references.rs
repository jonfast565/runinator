use runinator_models::settings::{SecretReference, SettingKind};

pub fn collect_setting_paths(
    value: &serde_json::Value,
    paths: &mut std::collections::BTreeSet<(SettingKind, String, String)>,
) {
    match value {
        serde_json::Value::String(text) => {
            if let Some(reference) = SecretReference::parse(text) {
                paths.insert((SettingKind::Secret, reference.scope, reference.name));
            }
        }
        serde_json::Value::Array(values) => {
            for value in values {
                collect_setting_paths(value, paths);
            }
        }
        serde_json::Value::Object(object) => {
            if let Some(parts) = object
                .get("$ref")
                .and_then(serde_json::Value::as_object)
                .and_then(|reference| reference.get("config"))
                .and_then(serde_json::Value::as_array)
                && let (Some(scope), Some(name)) = (
                    parts.first().and_then(serde_json::Value::as_str),
                    parts.get(1).and_then(serde_json::Value::as_str),
                )
            {
                paths.insert((SettingKind::Config, scope.to_string(), name.to_string()));
            }
            for (key, value) in object {
                if key != "artifact_refs" {
                    collect_setting_paths(value, paths);
                }
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod setting_references_tests;
