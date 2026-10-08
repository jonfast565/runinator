mod dynamo;
mod errors;

use log::info;
use runinator_models::providers::ActionAuthenticationAlternative;
use runinator_models::providers::ActionAuthenticationMetadata;
use runinator_models::providers::ActionMetadata;
use runinator_models::providers::ExecutionProfileSupport;
use runinator_models::providers::ParameterMetadata;
use runinator_models::providers::ProviderMetadata;
use runinator_models::providers::ProviderRuntimeMetadata;
use runinator_models::providers::ResultMetadata;
use runinator_models::providers::RuninatorType;
use runinator_models::runs::ProviderExecutionRequest;
use runinator_models::runs::TaskExecutionResult;
use runinator_platform::errors::SendableError;
use runinator_plugin::provider::{Provider, ProviderEventSink};
use serde_json::json;
use std::sync::Arc;

#[derive(Clone)]
pub struct AwsProvider;

impl Provider for AwsProvider {
    fn name(&self) -> String {
        "aws".to_string()
    }

    fn metadata(&self) -> ProviderMetadata {
        ProviderMetadata {
            name: self.name(),
            actions: vec![
                ActionMetadata::new("dynamo_dump", "Export DynamoDB rows to an artifact")
                    .with_parameters(vec![
                        ParameterMetadata::required("table_name", RuninatorType::String),
                        ParameterMetadata::required("dump_folder", RuninatorType::String),
                        ParameterMetadata::optional("region", RuninatorType::String),
                        ParameterMetadata::optional(
                            "query_type",
                            RuninatorType::Enum(vec![
                                json!("query").into(),
                                json!("partiql").into(),
                            ]),
                        )
                        .with_default(json!("query")),
                        ParameterMetadata::optional(
                            "key_condition_expression",
                            RuninatorType::String,
                        ),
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

    fn execute_service(
        &self,
        request: ProviderExecutionRequest,
        _sink: Option<Arc<dyn ProviderEventSink>>,
        _token: runinator_platform::cancellation_token::CancellationToken,
    ) -> Result<TaskExecutionResult, SendableError> {
        info!("Running AWS provider call '{}'", request.action_function);

        match request.action_function.as_str() {
            "dynamo_dump" => {
                let result = dynamo::run_dynamo_dump(request)?;
                Ok(TaskExecutionResult {
                    message: Some(format!(
                        "Exported {} DynamoDB row(s) to {}",
                        result.rows, result.artifact.uri
                    )),
                    output_json: Some(
                        json!({
                            "provider": "AWS",
                            "service": "DynamoDB",
                            "rows": result.rows,
                            "artifact": result.artifact,
                        })
                        .into(),
                    ),
                    chunks: Vec::new(),
                    artifacts: vec![result.artifact],
                })
            }
            _ => Err(errors::UNSUPPORTED_CALL.error(format!(
                "Unsupported AWS provider call '{}'",
                request.action_function
            ))),
        }
    }
}

fn artifact_type() -> RuninatorType {
    RuninatorType::structure([
        ("name", RuninatorType::String),
        ("mime_type", RuninatorType::String),
        ("size_bytes", RuninatorType::Integer),
        ("uri", RuninatorType::String),
        ("metadata", RuninatorType::map(RuninatorType::Any)),
    ])
}

#[cfg(test)]
mod lib_tests;
