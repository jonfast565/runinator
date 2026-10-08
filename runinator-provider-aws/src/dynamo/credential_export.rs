use super::ExportedCredentials;
use aws_credential_types::Credentials;
use runinator_models::execution_profiles::MaterializedExecutionProfile;
use runinator_platform::{
    cancellation_token::CancellationToken,
    errors::{SendableError, to_sendable},
    process_runner::{ProcessFailure, ProcessRequest, ProcessRunner},
};
use std::{process::Command, time::Duration};

pub(super) struct CredentialExport<'a> {
    pub(super) profile: &'a MaterializedExecutionProfile,
    pub(super) timeout: Duration,
    pub(super) cancellation: &'a CancellationToken,
}

impl CredentialExport<'_> {
    pub(super) fn run(&self, runner: &dyn ProcessRunner) -> Result<Credentials, SendableError> {
        if self.cancellation.is_cancelled() {
            return Err(crate::errors::CANCELED.bare());
        }
        if self.timeout.is_zero() {
            return Err(crate::errors::CREDENTIAL_EXPORT_TIMEOUT.bare());
        }
        let mut command = Command::new("aws");
        command.args(["configure", "export-credentials", "--format", "process"]);
        runinator_provider_support::apply_execution_profile(&mut command, Some(self.profile));
        let result = runner
            .run(ProcessRequest {
                command: &mut command,
                input: None,
                timeout: self.timeout,
                cancellation: self.cancellation,
                sink: None,
            })
            .map_err(|error| match error {
                ProcessFailure::Canceled => crate::errors::CANCELED.bare(),
                ProcessFailure::TimedOut => crate::errors::CREDENTIAL_EXPORT_TIMEOUT
                    .error(format!("after {} second(s)", self.timeout.as_secs())),
                ProcessFailure::Spawn(error) | ProcessFailure::Io(error) => to_sendable(error),
            })?;
        if !result.status.success() {
            return Err(to_sendable(std::io::Error::other(format!(
                "AWS credential export failed with {}",
                result.status
            ))));
        }
        let value: ExportedCredentials =
            serde_json::from_str(&result.output.stdout).map_err(to_sendable)?;
        Ok(Credentials::new(
            value.access_key_id,
            value.secret_access_key,
            value.session_token,
            None,
            "runinator-execution-profile",
        ))
    }
}

#[cfg(test)]
#[path = "credential_export_tests.rs"]
mod tests;
