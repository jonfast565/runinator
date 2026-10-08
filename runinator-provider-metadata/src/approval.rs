#![allow(unused_imports)]
use runinator_models::json;
use runinator_models::orchestration::DeliverySemantics;
use runinator_models::providers::*;
use runinator_models::types::RuninatorField;
use runinator_models::value::Value;

pub const DEFAULT_APPROVAL_TYPE: &str = "generic";
pub const DEFAULT_PROMPT: &str = "Approval required";
pub fn metadata() -> ProviderMetadata {
    ProviderMetadata {
        name: "approval".into(),
        actions: vec![
            ActionMetadata::new("request", "Request manual approval to proceed")
                .with_parameters(vec![
                    ParameterMetadata::optional("approval_type", RuninatorType::String)
                        .with_default(json!(DEFAULT_APPROVAL_TYPE)),
                    ParameterMetadata::optional("prompt", RuninatorType::String)
                        .with_default(json!(DEFAULT_PROMPT)),
                ])
                .with_results(vec![
                    ResultMetadata::new("approval_type", RuninatorType::String),
                    ResultMetadata::new("prompt", RuninatorType::String),
                    ResultMetadata::new("metadata", RuninatorType::map(RuninatorType::Any)),
                ]),
        ],
        metadata: ProviderRuntimeMetadata::default(),
    }
}
