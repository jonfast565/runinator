use crate::errors::API;
use k8s_openapi::api::core::v1::Pod;
use kube::{Api, api::ListParams};
use runinator_platform::{cancellation_token::CancellationToken, errors::SendableError};
use std::time::Instant;

pub async fn wait_pod(
    api: &Api<Pod>,
    job: &str,
    deadline: Instant,
    token: &CancellationToken,
) -> Result<Pod, SendableError> {
    loop {
        check(deadline, token)?;
        let pods = bounded(
            api.list(&ListParams::default().labels(&format!("job-name={job}"))),
            deadline,
            token,
        )
        .await?;
        if let Some(pod) = pods.items.into_iter().next() {
            let phase = pod
                .status
                .as_ref()
                .and_then(|status| status.phase.as_deref())
                .unwrap_or_default();
            if let Some(status) = &pod.status {
                for container in status.container_statuses.iter().flatten() {
                    if let Some(waiting) = container
                        .state
                        .as_ref()
                        .and_then(|state| state.waiting.as_ref())
                        && matches!(
                            waiting.reason.as_deref(),
                            Some(
                                "ErrImagePull"
                                    | "ImagePullBackOff"
                                    | "CreateContainerConfigError"
                                    | "InvalidImageName"
                            )
                        )
                    {
                        return Err(API.error(format!(
                            "executor image cannot start: {}",
                            waiting
                                .message
                                .as_deref()
                                .unwrap_or("image pull/configuration failure")
                        )));
                    }
                }
            }
            if phase == "Running" {
                return Ok(pod);
            }
            if matches!(phase, "Failed" | "Succeeded") {
                return Err(API.error(format!("executor pod terminated before staging ({phase})")));
            }
        }
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }
}

pub fn check(deadline: Instant, token: &CancellationToken) -> Result<(), SendableError> {
    if token.is_cancelled() {
        return Err(runinator_package_runtime::errors::INVOCATION_CANCELED
            .error("Kubernetes invocation canceled"));
    }
    if Instant::now() >= deadline {
        return Err(runinator_package_runtime::errors::INVOCATION_TIMEOUT
            .error("Kubernetes invocation timed out"));
    }
    Ok(())
}

#[cfg(test)]
#[path = "session_tests.rs"]
mod tests;

pub(crate) async fn bounded<T>(
    future: impl std::future::Future<Output = Result<T, kube::Error>>,
    deadline: Instant,
    token: &CancellationToken,
) -> Result<T, SendableError> {
    check(deadline, token)?;
    tokio::select! {
        result = future => result.map_err(|error| API.error(error)),
        _ = token.cancelled() => Err(runinator_package_runtime::errors::INVOCATION_CANCELED.error("Kubernetes API request canceled")),
        _ = tokio::time::sleep(deadline.saturating_duration_since(Instant::now())) => Err(runinator_package_runtime::errors::INVOCATION_TIMEOUT.error("Kubernetes API request deadline expired")),
    }
}
