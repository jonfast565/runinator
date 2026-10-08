use std::sync::Arc;

use runinator_models::json;
use runinator_models::providers::ActionMetadata;
use runinator_models::providers::ParameterMetadata;
use runinator_models::providers::ProviderMetadata;
use runinator_models::providers::ProviderRuntimeMetadata;
use runinator_models::providers::ResultMetadata;
use runinator_models::providers::RuninatorType;
use runinator_models::runs::ProviderExecutionRequest;
use runinator_models::runs::TaskExecutionResult;
use runinator_models::value::Value;
use runinator_platform::errors::SendableError;
use runinator_plugin::provider::{Provider, ProviderEventSink};

use crate::{
    approval_params::{ApprovalParams, DEFAULT_APPROVAL_TYPE, DEFAULT_PROMPT},
    approval_result::ApprovalResult,
    errors,
};

#[derive(Clone)]
pub struct ApprovalProvider;

impl Provider for ApprovalProvider {
    fn name(&self) -> String {
        "approval".into()
    }

    fn metadata(&self) -> ProviderMetadata {
        ProviderMetadata {
            name: self.name(),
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

    fn execute_service(
        &self,
        request: ProviderExecutionRequest,
        _sink: Option<Arc<dyn ProviderEventSink>>,
        _token: runinator_platform::cancellation_token::CancellationToken,
    ) -> Result<TaskExecutionResult, SendableError> {
        let params: ApprovalParams =
            runinator_provider_support::parse_params(&request, &errors::INVALID_PARAMS)?;
        let result = ApprovalResult {
            approval_type: params
                .approval_type
                .unwrap_or_else(|| DEFAULT_APPROVAL_TYPE.into()),
            prompt: params.prompt.unwrap_or_else(|| DEFAULT_PROMPT.into()),
            metadata: Value::Object(params.metadata),
        };
        Ok(TaskExecutionResult {
            message: Some("Approval request prepared".into()),
            output_json: serde_json::to_value(result).ok().map(Into::into),
            chunks: Vec::new(),
            artifacts: Vec::new(),
        })
    }
}

#[cfg(test)]
#[path = "approval_provider_tests.rs"]
mod approval_provider_tests;
