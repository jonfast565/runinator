use crate::KubernetesExecutorConfig;
use runinator_package_runtime::{InvocationOutcome, InvocationRequest, InvocationRuntime};
use runinator_platform::{cancellation_token::CancellationToken, errors::SendableError};
use runinator_sandbox::LineSink;
use std::sync::Arc;

pub struct KubernetesInvocationRuntime {
    pub config: KubernetesExecutorConfig,
}

impl InvocationRuntime for KubernetesInvocationRuntime {
    fn readiness(&self) -> Result<(), SendableError> {
        crate::readiness::verify(&self.config)
    }
    fn name(&self) -> &'static str {
        "kubernetes"
    }
    fn invoke(
        &self,
        request: &InvocationRequest,
        logs: Option<Arc<dyn LineSink>>,
        token: CancellationToken,
    ) -> Result<InvocationOutcome, SendableError> {
        let request = request.with_effective_execution();
        if request.runtime.execution == runinator_models::packages::PackageExecutionMode::Host {
            return runinator_package_runtime::HostInvocationRuntime.invoke(&request, logs, token);
        }
        self.config.validate()?;
        if request.limits.pids < self.config.pid_cap as i64 {
            return Err(crate::errors::LIMITS.error(format!(
                "requested PID limit {} is stricter than the verified executor pool cap {}",
                request.limits.pids, self.config.pid_cap
            )));
        }
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|error| crate::errors::API.error(error))?
            .block_on(crate::execution::invoke(
                &self.config,
                &request,
                logs,
                token,
            ))
    }
}
