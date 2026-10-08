use super::*;

#[derive(Clone, Copy, Default)]
pub struct HttpProvider;

impl Provider for HttpProvider {
    fn name(&self) -> String {
        "http".into()
    }

    fn metadata(&self) -> ProviderMetadata {
        runinator_provider_metadata::http::metadata()
    }

    fn execute_service(
        &self,
        request: ProviderExecutionRequest,
        _sink: Option<Arc<dyn runinator_plugin::provider::ProviderEventSink>>,
        token: CancellationToken,
    ) -> Result<TaskExecutionResult, SendableError> {
        if token.is_cancelled() {
            return Err(REQUEST_FAILED.error("HTTP request was canceled before dispatch"));
        }
        let params: RequestParams = serde_json::from_value(request.parameters.clone().into())
            .map_err(|error| INVALID_PARAMS.error(error))?;
        execute_request(&request, params)
    }
}
