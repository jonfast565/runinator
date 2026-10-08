//! Shared circuit state and request execution for an adapter-host client.
use super::*;
use tower::{ServiceExt, service_fn};
use tower_resilience_circuitbreaker::{CircuitBreakerError, CircuitBreakerLayer, FnClassifier};

const DEFAULT_CIRCUIT_FAILURE_THRESHOLD: usize = 5;
const DEFAULT_CIRCUIT_COOLDOWN_SECONDS: u64 = 30;

type HttpResult = std::result::Result<reqwest::Response, reqwest::Error>;
type HttpClassifier = fn(&HttpResult) -> bool;
type HttpCircuitLayer = CircuitBreakerLayer<FnClassifier<HttpClassifier>>;

#[derive(Clone)]
pub(crate) struct AdapterCircuit {
    enabled: bool,
    cooldown: Duration,
    layer: HttpCircuitLayer,
}

impl AdapterCircuit {
    pub(crate) fn from_env() -> Self {
        let enabled = env::flag_or("RUNINATOR_ADAPTER_CLIENT_CIRCUIT_BREAKER_ENABLED", true);
        let failures = env::parse_positive_or(
            "RUNINATOR_ADAPTER_CLIENT_CIRCUIT_BREAKER_FAILURE_THRESHOLD",
            DEFAULT_CIRCUIT_FAILURE_THRESHOLD,
        );
        let cooldown = Duration::from_secs(env::parse_positive_or(
            "RUNINATOR_ADAPTER_CLIENT_CIRCUIT_BREAKER_COOLDOWN_SECONDS",
            DEFAULT_CIRCUIT_COOLDOWN_SECONDS,
        ));
        Self::new(enabled, failures, cooldown)
    }

    pub(crate) fn new(enabled: bool, failures: usize, cooldown: Duration) -> Self {
        let (layer, _) = CircuitBreakerLayer::builder()
            .name("adapter_host")
            .consecutive_failures(failures.max(1))
            .wait_duration_in_open(cooldown)
            .permitted_calls_in_half_open(1)
            .failure_classifier(adapter_host_failure as HttpClassifier)
            .on_state_transition(|from, to| {
                log::warn!("adapter-host circuit transitioned from {from:?} to {to:?}");
                metrics::counter!(
                    "runinator_adapter_host_circuit_breaker_transitions_total",
                    "target" => "adapter_host",
                    "from" => format!("{from:?}"),
                    "to" => format!("{to:?}"),
                )
                .increment(1);
            })
            .on_call_rejected(|| {
                log::warn!("adapter-host request rejected because the local circuit is open");
                metrics::counter!(
                    "runinator_adapter_host_circuit_breaker_rejections_total",
                    "target" => "adapter_host",
                )
                .increment(1);
            })
            .build_with_handle()
            .expect("adapter-host circuit breaker uses a validated static configuration");
        Self {
            enabled,
            cooldown,
            layer,
        }
    }

    pub(crate) async fn send(
        &self,
        client: &reqwest::Client,
        builder: reqwest::RequestBuilder,
    ) -> Result<reqwest::Response> {
        let request = builder.build().map_err(AdapterClientError::Request)?;
        let client = client.clone();
        if !self.enabled {
            return runinator_platform::http::send_async(&client, request)
                .await
                .map_err(AdapterClientError::Request);
        }
        let service = service_fn(move |request| {
            let client = client.clone();
            async move { runinator_platform::http::send_async(&client, request).await }
        });
        match self.layer.layer_fn(service).oneshot(request).await {
            Ok(response) => Ok(response),
            Err(CircuitBreakerError::OpenCircuit) => Err(AdapterClientError::CircuitOpen {
                retry_after_seconds: self.cooldown.as_secs().max(1),
            }),
            Err(CircuitBreakerError::Inner(error)) => Err(AdapterClientError::Request(error)),
        }
    }
}

fn adapter_host_failure(result: &HttpResult) -> bool {
    match result {
        Ok(response) => {
            response.status() == reqwest::StatusCode::REQUEST_TIMEOUT
                || response.status() == reqwest::StatusCode::TOO_MANY_REQUESTS
                || response.status().is_server_error()
        }
        Err(_) => true,
    }
}

#[cfg(test)]
#[path = "adapter_circuit_tests.rs"]
mod adapter_circuit_tests;
