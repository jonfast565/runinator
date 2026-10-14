use crate::KubernetesExecutorConfig;
use kube::Client;
use runinator_package_runtime::InvocationRequest;
use runinator_platform::cancellation_token::CancellationToken;
use runinator_sandbox::LineSink;
use std::{path::Path, sync::Arc, time::Instant};

pub(crate) struct ImageBuild<'a> {
    pub client: Client,
    pub config: &'a KubernetesExecutorConfig,
    pub request: &'a InvocationRequest,
    pub context: &'a Path,
    pub key: &'a str,
    pub logs: Option<Arc<dyn LineSink>>,
    pub deadline: Instant,
    pub token: CancellationToken,
}
