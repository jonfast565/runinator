#![allow(unused_imports)]
use runinator_models::json;
use runinator_models::orchestration::DeliverySemantics;
use runinator_models::providers::*;
use runinator_models::types::RuninatorField;
use runinator_models::value::Value;

pub fn metadata() -> ProviderMetadata {
    ProviderMetadata {
        name: "aws".to_string(),
        actions: vec![
            ActionMetadata::new("dynamo_dump", "Export DynamoDB rows to an artifact")
                .with_parameters(vec![
                    ParameterMetadata::required("table_name", RuninatorType::String),
                    ParameterMetadata::required("dump_folder", RuninatorType::String),
                    ParameterMetadata::optional("region", RuninatorType::String),
                    ParameterMetadata::optional(
                        "query_type",
                        RuninatorType::Enum(vec![json!("query").into(), json!("partiql").into()]),
                    )
                    .with_default(json!("query")),
                    ParameterMetadata::optional("key_condition_expression", RuninatorType::String),
                    ParameterMetadata::optional("partiql_statement", RuninatorType::String),
                    ParameterMetadata::optional(
                        "format",
                        RuninatorType::Enum(vec![json!("excel").into(), json!("csv").into()]),
                    )
                    .with_default(json!("excel")),
                ])
                .with_results(vec![
                    ResultMetadata::new("provider", RuninatorType::String),
                    ResultMetadata::new("service", RuninatorType::String),
                    ResultMetadata::new("rows", RuninatorType::Integer),
                    ResultMetadata::new("artifact", artifact_type()),
                ])
                .with_authentication(ActionAuthenticationMetadata::optional(vec![
                    ActionAuthenticationAlternative::ExecutionProfile,
                ]))
                .with_credential_scopes(["aws"]),
        ],
        metadata: ProviderRuntimeMetadata {
            credential_scopes: vec!["aws".into()],
            contract: None,
            execution_profile: ExecutionProfileSupport::InProcess,
        },
    }
}

pub fn artifact_type() -> RuninatorType {
    RuninatorType::structure([
        ("name", RuninatorType::String),
        ("mime_type", RuninatorType::String),
        ("size_bytes", RuninatorType::Integer),
        ("uri", RuninatorType::String),
        ("metadata", RuninatorType::map(RuninatorType::Any)),
    ])
}
