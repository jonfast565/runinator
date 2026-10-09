use runinator_platform::{
    errors::{ErrorDescriptor, SendableError},
    process_runner::ProcessFailure,
};
use std::time::Duration;

pub(crate) struct CommandProcessErrors {
    pub label: &'static str,
    pub canceled: ErrorDescriptor,
    pub timeout: ErrorDescriptor,
    pub spawn: ErrorDescriptor,
}

impl CommandProcessErrors {
    pub fn map(&self, error: ProcessFailure, timeout: Duration, binary: &str) -> SendableError {
        match error {
            ProcessFailure::Canceled => self.canceled.bare(),
            ProcessFailure::TimedOut => self.timeout.error(format!(
                "{} timed out after {} seconds",
                self.label,
                timeout.as_secs()
            )),
            ProcessFailure::Spawn(error) => self
                .spawn
                .error(format!("failed to spawn {binary}: {error}")),
            ProcessFailure::Io(error) => Box::new(error),
        }
    }
}
#[cfg(test)]
#[path = "command_process_errors_tests.rs"]
mod tests;
