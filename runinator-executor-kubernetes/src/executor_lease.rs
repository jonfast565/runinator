use crate::{
    errors::{API, PREPARATION},
    session,
};
use k8s_openapi::api::coordination::v1::{Lease, LeaseSpec};
use kube::{
    Api,
    api::{DeleteParams, PostParams},
};
use runinator_platform::{cancellation_token::CancellationToken, errors::SendableError};
use std::time::{Duration, Instant};

pub(crate) struct ExecutorLease {
    api: Api<Lease>,
    name: String,
    holder: String,
    renewal: tokio::task::JoinHandle<()>,
}
impl ExecutorLease {
    pub async fn acquire(
        api: Api<Lease>,
        name: &str,
        deadline: Instant,
        token: &CancellationToken,
    ) -> Result<Self, SendableError> {
        let name = name.to_owned();
        let holder = uuid::Uuid::new_v4().to_string();
        loop {
            session::check(deadline, token)?;
            let now = k8s_openapi::jiff::Timestamp::now();
            let existing = session::bounded(api.get_opt(&name), deadline, token).await?;
            if let Some(lease) = &existing
                && (lease
                    .metadata
                    .labels
                    .as_ref()
                    .and_then(|labels| labels.get("runinator.io/owned"))
                    .map(String::as_str)
                    != Some("true")
                    || lease.metadata.uid.as_deref().is_none_or(str::is_empty)
                    || lease
                        .metadata
                        .resource_version
                        .as_deref()
                        .is_none_or(str::is_empty))
            {
                return Err(PREPARATION.error("executor lease has conflicting ownership"));
            }
            let mut lease = existing.clone().unwrap_or_default();
            let occupied = lease.spec.as_ref().is_some_and(|spec| {
                spec.holder_identity
                    .as_ref()
                    .is_some_and(|identity| !identity.is_empty())
                    && spec.renew_time.as_ref().is_some_and(|time| {
                        now.as_second() - time.0.as_second()
                            < i64::from(spec.lease_duration_seconds.unwrap_or(30))
                    })
            });
            if !occupied {
                lease.metadata.name = Some(name.clone());
                lease.metadata.labels = Some(std::collections::BTreeMap::from([(
                    "runinator.io/owned".into(),
                    "true".into(),
                )]));
                lease.spec = Some(LeaseSpec {
                    holder_identity: Some(holder.clone()),
                    lease_duration_seconds: Some(30),
                    renew_time: Some(k8s_openapi::apimachinery::pkg::apis::meta::v1::MicroTime(
                        now,
                    )),
                    ..Default::default()
                });
                let outcome = if existing.is_some() {
                    session::wait(
                        api.replace(&name, &PostParams::default(), &lease),
                        deadline,
                        token,
                    )
                    .await?
                } else {
                    session::wait(api.create(&PostParams::default(), &lease), deadline, token)
                        .await?
                };
                match outcome {
                    Ok(_) => break,
                    Err(kube::Error::Api(error)) if error.code == 409 => {}
                    Err(error) => return Err(API.error(error)),
                }
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
        let renew_api = api.clone();
        let renew_name = name.clone();
        let renew_holder = holder.clone();
        let token = token.clone();
        let renewal = tokio::spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_secs(5)).await;
                let renew = tokio::time::timeout(Duration::from_secs(10), async {
                    let mut lease = renew_api.get(&renew_name).await?;
                    let spec = lease
                        .spec
                        .as_mut()
                        .ok_or_else(|| PREPARATION.error("executor lease has no holder"))?;
                    if spec.holder_identity.as_deref() != Some(&renew_holder) {
                        return Err(PREPARATION.error("executor lease lost"));
                    }
                    spec.renew_time =
                        Some(k8s_openapi::apimachinery::pkg::apis::meta::v1::MicroTime(
                            k8s_openapi::jiff::Timestamp::now(),
                        ));
                    renew_api
                        .replace(&renew_name, &PostParams::default(), &lease)
                        .await?;
                    Ok::<_, SendableError>(())
                })
                .await;
                if !matches!(renew, Ok(Ok(()))) {
                    token.cancel();
                    break;
                }
            }
        });
        Ok(Self {
            api,
            name,
            holder,
            renewal,
        })
    }
    pub async fn release(mut self) {
        self.renewal.abort();
        let _ = tokio::time::timeout(Duration::from_secs(5), async {
            if let Ok(lease) = self.api.get(&self.name).await
                && lease
                    .spec
                    .as_ref()
                    .and_then(|spec| spec.holder_identity.as_deref())
                    == Some(&self.holder)
                && lease
                    .metadata
                    .uid
                    .as_deref()
                    .is_some_and(|uid| !uid.is_empty())
                && lease
                    .metadata
                    .resource_version
                    .as_deref()
                    .is_some_and(|version| !version.is_empty())
            {
                let params = DeleteParams {
                    preconditions: Some(kube::api::Preconditions {
                        uid: lease.metadata.uid,
                        resource_version: lease.metadata.resource_version,
                    }),
                    ..Default::default()
                };
                let _ = self.api.delete(&self.name, &params).await;
            }
        })
        .await;
        self.holder.clear();
    }
}
impl Drop for ExecutorLease {
    fn drop(&mut self) {
        self.renewal.abort();
    }
}

#[cfg(test)]
#[path = "executor_lease_tests.rs"]
mod tests;
