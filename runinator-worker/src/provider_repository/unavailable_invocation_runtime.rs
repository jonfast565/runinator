use runinator_package_runtime::{InvocationOutcome, InvocationRequest, InvocationRuntime};
use runinator_platform::{cancellation_token::CancellationToken, errors::SendableError};
use runinator_sandbox::LineSink;
use std::sync::Arc;
pub(super) struct UnavailableInvocationRuntime(pub &'static str, pub String);
impl InvocationRuntime for UnavailableInvocationRuntime {
    fn readiness(&self) -> Result<(), SendableError> {
        Err(runinator_package_runtime::errors::RUNTIME_UNAVAILABLE.error(&self.1))
    }
    fn name(&self) -> &'static str {
        self.0
    }
    fn invoke(
        &self,
        request: &InvocationRequest,
        logs: Option<Arc<dyn LineSink>>,
        token: CancellationToken,
    ) -> Result<InvocationOutcome, SendableError> {
        if request
            .execution_policy
            .effective_mode(request.runtime.execution)
            == runinator_models::packages::PackageExecutionMode::Host
        {
            return runinator_package_runtime::HostInvocationRuntime.invoke(request, logs, token);
        }
        Err(runinator_package_runtime::errors::RUNTIME_UNAVAILABLE.error(&self.1))
    }
}
