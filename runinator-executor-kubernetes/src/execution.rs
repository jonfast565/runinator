use crate::{
    KubernetesExecutorConfig, errors::API, job_guard::JobGuard, preparation, resources, session,
};
use k8s_openapi::api::batch::v1::Job;
use kube::{Api, Client, api::PostParams};
use runinator_package_runtime::{InvocationOutcome, InvocationRequest};
use runinator_platform::{cancellation_token::CancellationToken, errors::SendableError};
use runinator_sandbox::LineSink;
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

pub async fn invoke(
    config: &KubernetesExecutorConfig,
    request: &InvocationRequest,
    logs: Option<Arc<dyn LineSink>>,
    token: CancellationToken,
) -> Result<InvocationOutcome, SendableError> {
    request
        .runtime
        .validate()
        .map_err(|error| runinator_package_runtime::errors::INVALID_REQUEST.error(error))?;
    request.max_output_bytes()?;
    let started = Instant::now();
    let deadline = started + Duration::from_secs(request.effective_timeout_secs());
    let client = Client::try_default()
        .await
        .map_err(|error| API.error(error))?;
    let (_prepared, image, plan) = preparation::prepare(
        client.clone(),
        config,
        request,
        logs.clone(),
        deadline,
        token.clone(),
    )
    .await?;
    session::check(deadline, &token)?;
    let jobs: Api<Job> = Api::namespaced(client.clone(), &config.namespace);
    let name = invocation_name(request);
    // An unknown create outcome is recovered by name; a second Job is never launched for it.
    let lease = crate::executor_lease::ExecutorLease::acquire(
        Api::namespaced(client.clone(), &config.namespace),
        &name,
        deadline,
        &token,
    )
    .await?;
    let job = resources::invocation_job(
        config,
        request,
        &image,
        &name,
        deadline
            .saturating_duration_since(Instant::now())
            .as_secs()
            .max(1),
    )?;
    let (created, created_here) =
        match session::wait(jobs.create(&PostParams::default(), &job), deadline, &token).await? {
            Ok(job) => (job, true),
            Err(kube::Error::Api(error)) if error.code == 409 => (
                session::bounded(jobs.get(&name), deadline, &token).await?,
                false,
            ),
            Err(error) => match session::wait(jobs.get_opt(&name), deadline, &token).await? {
                Ok(Some(existing)) => (existing, false),
                _ => return Err(API.error(error)),
            },
        };
    if !created_here {
        crate::job_validation::job(&job, &created, request.effective_timeout_secs())?;
    }
    let mut guard = JobGuard {
        api: jobs,
        uid: created.metadata.uid.clone(),
        name: Some(name.clone()),
    };
    let result = async {
        crate::job_validation::job(&job, &created, request.effective_timeout_secs())?;
        crate::invocation_session::InvocationSession {
            config,
            request,
            client,
            created,
            plan,
            logs,
            token,
            started,
            deadline,
        }
        .run()
        .await
    }
    .await;
    guard.cleanup().await;
    lease.release().await;
    result
}

fn invocation_name(request: &InvocationRequest) -> String {
    let context = &request.context;
    let identity = context
        .get("effect_id")
        .and_then(|value| value.as_str())
        .map(str::to_owned)
        .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    let attempt = context
        .get("attempt")
        .and_then(|value| value.as_i64())
        .unwrap_or(0);
    format!(
        "runinator-invoke-{}",
        &runinator_hash::sha256_hex(format!("{identity}:{attempt}").as_bytes())[..40]
    )
}
