use super::*;

pub struct PackageInvocationRuntime;

impl InvocationRuntime for PackageInvocationRuntime {
    fn name(&self) -> &'static str {
        "package"
    }
    fn invoke(
        &self,
        request: &InvocationRequest,
        logs: Option<Arc<dyn LineSink>>,
        token: CancellationToken,
    ) -> Result<InvocationOutcome, SendableError> {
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
