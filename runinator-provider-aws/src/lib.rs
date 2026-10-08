mod dynamo;
mod errors;

use log::info;
use runinator_models::providers::ProviderMetadata;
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
        runinator_provider_metadata::aws::metadata()
    }

    fn execute_service(
        &self,
        request: ProviderExecutionRequest,
        _sink: Option<Arc<dyn ProviderEventSink>>,
        token: runinator_platform::cancellation_token::CancellationToken,
    ) -> Result<TaskExecutionResult, SendableError> {
        info!("Running AWS provider call '{}'", request.action_function);

        match request.action_function.as_str() {
            "dynamo_dump" => {
                let result = dynamo::run_dynamo_dump(request, token)?;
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

#[cfg(test)]
mod lib_tests;

#[allow(unused_imports)]
pub(crate) use runinator_provider_metadata::aws::artifact_type;
