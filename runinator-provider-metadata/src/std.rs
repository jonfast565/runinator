#![allow(unused_imports)]
use runinator_compute::{PureIntrinsics, effectful_signatures};
use runinator_models::foreign_languages::ForeignLanguage;
use runinator_models::json;
use runinator_models::orchestration::DeliverySemantics;
use runinator_models::providers::*;
use runinator_models::types::RuninatorField;
use runinator_models::value::Value;

pub const CONTEXT_KEY: &str = "context";
pub const EXPECTED_OUTPUT_TYPE_KEY: &str = "expected_output_type";
pub const LANGUAGE_KEY: &str = "language";
pub const RUNTIME_KEY: &str = "runtime";
pub const SOURCE_KEY: &str = "source";
pub fn metadata() -> ProviderMetadata {
    let mut actions = vec![
        ActionMetadata::new("code", "execute foreign compute code in a docker container")
            .with_parameters(vec![
                ParameterMetadata::required(LANGUAGE_KEY, foreign_language_type())
                    .with_description("Language used to compile or run the source code."),
                ParameterMetadata::required(SOURCE_KEY, RuninatorType::String)
                    .with_description("Source code executed inside the configured container."),
                ParameterMetadata::required(RUNTIME_KEY, code_runtime_type()).with_description(
                    "Container image, optional toolchain overrides, environment, and limits.",
                ),
                ParameterMetadata::optional(CONTEXT_KEY, RuninatorType::Any).with_description(
                    "JSON value exposed to the foreign program as its input context.",
                ),
                ParameterMetadata::optional(EXPECTED_OUTPUT_TYPE_KEY, RuninatorType::Any)
                    .with_description(
                        "Optional Runinator type used to validate the returned JSON value.",
                    ),
            ]),
    ];
    actions.extend(PureIntrinsics::signatures());
    actions.extend(effectful_signatures());
    ProviderMetadata {
        name: "std".to_string(),
        actions,
        metadata: ProviderRuntimeMetadata::default(),
    }
}

pub fn foreign_language_type() -> RuninatorType {
    RuninatorType::Enum(
        ForeignLanguage::ALL
            .iter()
            .map(|language| Value::from(language.canonical()))
            .collect(),
    )
}

pub fn code_runtime_type() -> RuninatorType {
    RuninatorType::typed_structure([
        ("image", RuninatorField::required(RuninatorType::String)),
        (
            "setup_script",
            RuninatorField::optional(RuninatorType::String),
        ),
        (
            "environment",
            RuninatorField::optional(RuninatorType::map(RuninatorType::String)),
        ),
        (
            "toolchain",
            RuninatorField::optional(RuninatorType::typed_structure([
                (
                    "executable",
                    RuninatorField::optional(RuninatorType::String),
                ),
                (
                    "build_args",
                    RuninatorField::optional(RuninatorType::array(RuninatorType::String)),
                ),
                (
                    "run_args",
                    RuninatorField::optional(RuninatorType::array(RuninatorType::String)),
                ),
            ])),
        ),
        (
            "limits",
            RuninatorField::optional(RuninatorType::typed_structure([
                ("memory_mb", RuninatorField::optional(positive_integer())),
                ("cpu_millis", RuninatorField::optional(positive_integer())),
                ("pids", RuninatorField::optional(positive_integer())),
                ("tmpfs_mb", RuninatorField::optional(positive_integer())),
                (
                    "max_output_bytes",
                    RuninatorField::optional(positive_integer()),
                ),
            ])),
        ),
    ])
}

pub fn positive_integer() -> RuninatorType {
    RuninatorType::Range {
        base: Box::new(RuninatorType::Integer),
        min: Some(Value::from(1)),
        max: None,
    }
}
