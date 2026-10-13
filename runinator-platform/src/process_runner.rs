//! non-interactive process execution with concurrent output draining.
use crate::cancellation_token::CancellationToken;
use crate::process_capture::ProcessEventSink;
use crate::process_capture::{ProcessOutput, ProcessOutputPump};
use std::{
    io::{self, Write},
    process::{Command, ExitStatus, Stdio},
    sync::Arc,
    thread,
    time::{Duration, Instant},
};

/// providers map failures into their own numbered error dictionaries.
#[derive(Debug)]
pub enum ProcessFailure {
    Spawn(io::Error),
    Io(io::Error),
    Canceled,
    TimedOut,
}

#[cfg(test)]
#[path = "process_runner_tests.rs"]
mod tests;

mod process_request;
pub use process_request::ProcessRequest;

mod process_result;
pub use process_result::ProcessResult;

#[path = "process_runner/process_runner.rs"]
mod runner;
pub use runner::ProcessRunner;

mod native_process_runner;
pub use native_process_runner::NativeProcessRunner;

impl ProcessFailure {
    pub fn descriptor(&self) -> crate::errors::ErrorDescriptor {
        match self {
            Self::Spawn(_) => crate::errors::PROCESS_SPAWN,
            Self::Io(_) => crate::errors::PROCESS_IO,
            Self::Canceled => crate::errors::PROCESS_CANCELED,
            Self::TimedOut => crate::errors::PROCESS_TIMEOUT,
        }
    }
}
impl std::fmt::Display for ProcessFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let descriptor = self.descriptor();
        write!(f, "{} - {}", descriptor.code, descriptor.summary)?;
        if let Self::Spawn(error) | Self::Io(error) = self {
            write!(f, ": {error}")?;
        }
        Ok(())
    }
}
impl std::error::Error for ProcessFailure {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Spawn(error) | Self::Io(error) => Some(error),
            _ => None,
        }
    }
}

mod child_guard;
pub use child_guard::ChildGuard;
mod process_tree_guard;
pub use process_tree_guard::ProcessTreeGuard;
#[cfg(windows)]
mod windows_job;

#[cfg(unix)]
mod process_descendants;
#[cfg(unix)]
mod process_identity;
