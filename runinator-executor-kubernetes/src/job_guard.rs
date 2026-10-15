use k8s_openapi::api::batch::v1::Job;
use kube::{
    Api,
    api::{DeleteParams, PropagationPolicy},
};

/// owns one Job and its dependent resources until explicit cleanup succeeds.
pub(crate) struct JobGuard {
    pub api: Api<Job>,
    pub name: Option<String>,
    pub uid: Option<String>,
}
impl JobGuard {
    pub async fn cleanup(&mut self) {
        if self.uid.as_deref().is_none_or(str::is_empty) {
            return;
        }
        if let Some(name) = &self.name {
            let deleted = tokio::time::timeout(
                std::time::Duration::from_secs(5),
                self.api.delete(
                    name,
                    &DeleteParams {
                        preconditions: Some(kube::api::Preconditions {
                            uid: self.uid.clone(),
                            resource_version: None,
                        }),
                        propagation_policy: Some(PropagationPolicy::Foreground),
                        ..Default::default()
                    },
                ),
            )
            .await;
            if matches!(deleted, Ok(Ok(_)))
                || matches!(deleted, Ok(Err(kube::Error::Api(ref error))) if matches!(error.code, 404 | 409))
            {
                self.name = None;
            }
        }
    }
}
impl Drop for JobGuard {
    fn drop(&mut self) {
        let Some(name) = self.name.take() else {
            return;
        };
        if self.uid.as_deref().is_none_or(str::is_empty) {
            return;
        }
        let api = self.api.clone();
        let uid = self.uid.clone();
        if let Ok(runtime) = tokio::runtime::Handle::try_current() {
            runtime.spawn(async move {
                let _ = tokio::time::timeout(
                    std::time::Duration::from_secs(5),
                    api.delete(
                        &name,
                        &DeleteParams {
                            preconditions: Some(kube::api::Preconditions {
                                uid,
                                resource_version: None,
                            }),
                            propagation_policy: Some(PropagationPolicy::Foreground),
                            ..Default::default()
                        },
                    ),
                )
                .await;
            });
        }
    }
}
