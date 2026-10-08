#![allow(unused_imports)]
use runinator_models::json;
use runinator_models::orchestration::DeliverySemantics;
use runinator_models::providers::*;
use runinator_models::types::RuninatorField;
use runinator_models::value::Value;

pub fn metadata() -> ProviderMetadata {
    ProviderMetadata {
        name: "console".to_string(),
        actions: vec![
            ActionMetadata::new("run", "Run a shell command")
                .with_parameters(vec![
                    ParameterMetadata::required("command", RuninatorType::String),
                    ParameterMetadata::optional("interactive", RuninatorType::Boolean)
                        .with_description(
                            "run attached to the worker's desktop session so the command can \
                                 prompt (browser login, Keychain dialog); output is not streamed",
                        ),
                ])
                .with_results(vec![
                    ResultMetadata::new("success", RuninatorType::Boolean),
                    ResultMetadata::new("exit_code", RuninatorType::Integer),
                    ResultMetadata::new("duration_ms", RuninatorType::Integer),
                    ResultMetadata::new("command", RuninatorType::String),
                ]),
            ActionMetadata::new("input", "Prompt for one line of terminal input")
                .with_parameters(vec![ParameterMetadata::required(
                    "prompt",
                    RuninatorType::String,
                )])
                .with_results(vec![ResultMetadata::new("value", RuninatorType::String)]),
        ],
        metadata: ProviderRuntimeMetadata::default(),
    }
}
