#![allow(unused_imports)]
use runinator_models::json;
use runinator_models::orchestration::DeliverySemantics;
use runinator_models::providers::*;
use runinator_models::types::RuninatorField;
use runinator_models::value::Value;

pub fn metadata() -> ProviderMetadata {
    let path_param = || ParameterMetadata::required("path", RuninatorType::String);
    ProviderMetadata {
        name: "local".to_string(),
        actions: vec![
            ActionMetadata::new("read_file", "Read a file from the local sandbox")
                .with_parameters(vec![path_param()])
                .with_results(vec![
                    ResultMetadata::new("path", RuninatorType::String),
                    ResultMetadata::new("size_bytes", RuninatorType::Integer),
                    ResultMetadata::new("mime_type", RuninatorType::String),
                    ResultMetadata::new("location", RuninatorType::String),
                    ResultMetadata::new("content", RuninatorType::String),
                ]),
            ActionMetadata::new("write_file", "Write a file into the local sandbox")
                .with_parameters(vec![
                    path_param(),
                    ParameterMetadata::required("content", RuninatorType::String),
                ])
                .with_results(vec![
                    ResultMetadata::new("path", RuninatorType::String),
                    ResultMetadata::new("size_bytes", RuninatorType::Integer),
                    ResultMetadata::new("location", RuninatorType::String),
                ]),
            ActionMetadata::new("list_dir", "List a directory in the local sandbox")
                .with_parameters(vec![path_param()])
                .with_results(vec![
                    ResultMetadata::new("path", RuninatorType::String),
                    ResultMetadata::new("entries", RuninatorType::array(RuninatorType::Any)),
                    ResultMetadata::new("location", RuninatorType::String),
                ]),
            ActionMetadata::new("stat", "Stat a path in the local sandbox")
                .with_parameters(vec![path_param()])
                .with_results(vec![
                    ResultMetadata::new("path", RuninatorType::String),
                    ResultMetadata::new("exists", RuninatorType::Boolean),
                    ResultMetadata::new("is_dir", RuninatorType::Boolean),
                    ResultMetadata::new("size_bytes", RuninatorType::Integer),
                    ResultMetadata::new("location", RuninatorType::String),
                ]),
            ActionMetadata::new("delete", "Delete a file in the local sandbox")
                .with_parameters(vec![path_param()])
                .with_results(vec![
                    ResultMetadata::new("path", RuninatorType::String),
                    ResultMetadata::new("deleted", RuninatorType::Boolean),
                    ResultMetadata::new("location", RuninatorType::String),
                ]),
        ],
        metadata: ProviderRuntimeMetadata::default(),
    }
}
