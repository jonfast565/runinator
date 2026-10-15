use crate::errors::API;
use k8s_openapi::api::{batch::v1::Job, core::v1::Pod};
use kube::{Api, api::ListParams};
use runinator_platform::{cancellation_token::CancellationToken, errors::SendableError};
use std::time::Instant;

pub async fn wait_pod(
    api: &Api<Pod>,
    job: &Job,
    deadline: Instant,
    token: &CancellationToken,
) -> Result<Pod, SendableError> {
    let name = job
        .metadata
        .name
        .as_deref()
        .ok_or_else(|| API.error("Job has no name"))?;
    let uid = job
        .metadata
        .uid
        .as_deref()
        .filter(|uid| !uid.is_empty())
        .ok_or_else(|| API.error("Job has no UID"))?;
    loop {
        check(deadline, token)?;
        let pods = bounded(
            api.list(&ListParams::default().labels(&format!("job-name={name}"))),
            deadline,
            token,
        )
        .await?;
        let mut owned = pods.items.into_iter().filter(|pod| {
            pod.metadata.deletion_timestamp.is_none()
                && pod
                    .metadata
                    .owner_references
                    .as_ref()
                    .is_some_and(|owners| {
                        owners.iter().any(|owner| {
                            owner.api_version == "batch/v1"
                                && owner.kind == "Job"
                                && owner.name == name
                                && owner.uid == uid
                                && owner.controller == Some(true)
                        })
                    })
        });
        let pod = owned.next();
        if owned.next().is_some() {
            return Err(API.error("multiple active pods belong to one executor Job"));
        }
        if let Some(pod) = pod {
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
                crate::job_validation::pod(job, &pod)?;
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
    wait(future, deadline, token)
        .await?
        .map_err(|error| API.error(error))
}

/// applies the effect deadline without erasing API status needed for conflict recovery.
pub(crate) async fn wait<F: std::future::Future>(
    future: F,
    deadline: Instant,
    token: &CancellationToken,
) -> Result<F::Output, SendableError> {
    check(deadline, token)?;
    tokio::select! {
        biased;
        _ = token.cancelled() => Err(runinator_package_runtime::errors::INVOCATION_CANCELED.error("Kubernetes operation canceled")),
        _ = tokio::time::sleep(deadline.saturating_duration_since(Instant::now())) => Err(runinator_package_runtime::errors::INVOCATION_TIMEOUT.error("Kubernetes operation deadline expired")),
        result = future => Ok(result),
    }
}
