#![allow(unused_imports)]
use runinator_models::json;
use runinator_models::orchestration::DeliverySemantics;
use runinator_models::providers::*;
use runinator_models::types::RuninatorField;
use runinator_models::value::Value;

pub fn metadata() -> ProviderMetadata {
    crate::builtin_metadata(include_str!(
        "../../packages/builtin/ai-command/runinator-package.json"
    ))
}

pub fn default_model() -> String {
    "claude-opus-5-5".into()
}

pub fn default_effort() -> Option<String> {
    Some("medium".into())
}

pub fn default_binary() -> String {
    "claude".into()
}

pub fn default_output_format() -> String {
    "json".into()
}

pub fn default_codex_binary() -> String {
    "codex".into()
}

pub fn default_codex_sandbox() -> String {
    "read_only".into()
}

pub fn default_copilot_binary() -> String {
    "copilot".into()
}
