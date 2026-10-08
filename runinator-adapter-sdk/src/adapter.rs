use crate::contract::{
    AdapterPollRequest, AdapterPollResponse, AdapterRequest, AdapterResponse,
    AdapterValidationRequest, AdapterValidationResponse,
};
use runinator_models::orchestration::AdapterKindMetadata;

pub trait Adapter: Default {
    fn metadata(&self) -> AdapterKindMetadata;
    fn validate(&self, request: AdapterValidationRequest) -> AdapterValidationResponse;
    fn handle(&self, request: AdapterRequest) -> AdapterResponse;

    /// Polling is optional for webhook-only adapters; ABI v2 validation remains required.
    fn poll(&self, _request: AdapterPollRequest) -> AdapterPollResponse {
        AdapterPollResponse {
            host_version: None,
            kind_version: None,
            events: Vec::new(),
            checkpoint: serde_json::Value::Null,
            retry_after_seconds: None,
            error: Some("adapter does not support polling".into()),
        }
    }
}
