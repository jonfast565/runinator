//! HTTP client facade for the adapter host. Both the web service (authoring, testing, webhook
//! delivery) and the engine's durable poll loop call the same process over the same contract, so
//! the url discovery, credential, and request shape live here once rather than in each caller.

use async_trait::async_trait;
use std::time::Duration;

mod client;
pub use client::{
    AdapterHostAdmin, AdapterHostClient, AdapterPoller, AdapterValidator, AdapterVerifier,
    HttpAdapterHostClient,
};

use runinator_adapter_contract::{
    AdapterPollRequest, AdapterPollResponse, AdapterRequest, AdapterResponse,
    AdapterValidationRequest, AdapterValidationResponse,
};
use runinator_models::orchestration::AdapterKindCatalogEntry;
use runinator_platform::env;
use serde::de::DeserializeOwned;
use thiserror::Error;

/// The adapter host runs a dynamically loaded adapter in a disposable child process, so a call can
/// legitimately outlast an ordinary control-plane request. Verification is interactive and stays
/// short; a poll enumerates an upstream provider and is given the longer budget.
const VERIFY_TIMEOUT: Duration = Duration::from_secs(30);
pub const POLL_TIMEOUT: Duration = Duration::from_secs(120);
const HOST_TOKEN_NOT_CONFIGURED: &str = "RUNINATOR_ADAPTER_HOST_TOKEN is not configured";

mod adapter_client_error;
pub use self::adapter_client_error::AdapterClientError;

pub type Result<T> = std::result::Result<T, AdapterClientError>;

mod adapter_circuit;
use adapter_circuit::AdapterCircuit;

/// The configured adapter-host base url, for diagnostics that report what this process will call.
pub fn host_url() -> String {
    env::string("RUNINATOR_ADAPTER_HOST_URL")
        .unwrap_or_else(|| "http://127.0.0.1:8790".into())
        .trim_end_matches('/')
        .to_owned()
}

/// The configured adapter-host credential. Exposed so a health endpoint can report whether one is
/// present without ever rendering its value.
pub fn host_token() -> Result<String> {
    env::string("RUNINATOR_ADAPTER_HOST_TOKEN")
        .ok_or_else(|| AdapterClientError::Configuration(HOST_TOKEN_NOT_CONFIGURED.into()))
}

async fn decode<T: DeserializeOwned>(response: reqwest::Response) -> Result<T> {
    let status = response.status();
    if !status.is_success() {
        let message = response.text().await.unwrap_or_default();
        return Err(AdapterClientError::Http { status, message });
    }
    response.json().await.map_err(AdapterClientError::Decode)
}
