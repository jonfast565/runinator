use super::*;

pub struct PackageInvocationRuntime;

impl InvocationRuntime for PackageInvocationRuntime {
    fn readiness(&self) -> Result<(), SendableError> {
        if !DockerInvocationRuntime::new().available() {
            return Err(crate::errors::RUNTIME_UNAVAILABLE
                .error("Docker is not installed or its daemon is unavailable"));
        }
        Ok(())
    }
    fn name(&self) -> &'static str {
        "docker"
    }
    fn invoke(
        &self,
        request: &InvocationRequest,
        logs: Option<Arc<dyn LineSink>>,
        token: CancellationToken,
    ) -> Result<InvocationOutcome, SendableError> {
        let request = &request.with_effective_execution();
        match request.runtime.execution {
            runinator_models::packages::PackageExecutionMode::Host => {
                HostInvocationRuntime.invoke(request, logs, token)
            }
            runinator_models::packages::PackageExecutionMode::Container => {
                DockerInvocationRuntime::new().invoke(request, logs, token)
            }
        }
    }
}
