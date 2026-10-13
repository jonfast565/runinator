use super::process_logs::ProcessLogs;
use crate::errors::{INVOCATION_CANCELED, INVOCATION_FAILED, INVOCATION_TIMEOUT};
use runinator_platform::{
    cancellation_token::CancellationToken, errors::SendableError,
    process_capture::ProcessOutputPump, process_runner::ProcessTreeGuard,
};
use std::{
    process::{Command, Stdio},
    sync::Arc,
    time::{Duration, Instant},
};

pub(super) fn run(
    command: &mut Command,
    logs: Arc<ProcessLogs>,
    deadline: Instant,
    token: &CancellationToken,
) -> Result<(), SendableError> {
    if token.is_cancelled() {
        return Err(INVOCATION_CANCELED.error("package canceled"));
    }
    if Instant::now() >= deadline {
        return Err(INVOCATION_TIMEOUT.error("package deadline expired"));
    }
    let mut child = ProcessTreeGuard::spawn(
        command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped()),
    )
    .map_err(|error| INVOCATION_FAILED.error(error.to_string()))?;
    let pump = ProcessOutputPump::start_bounded(&mut child, Some(logs.clone()), 4 * 1024 * 1024)
        .map_err(|error| INVOCATION_FAILED.error(error.to_string()))?;
    let result = loop {
        if token.is_cancelled() {
            break Err(INVOCATION_CANCELED.error("package canceled"));
        }
        if Instant::now() >= deadline {
            break Err(INVOCATION_TIMEOUT.error("package deadline expired"));
        }
        if logs.truncated.load(std::sync::atomic::Ordering::Acquire) {
            break Err(
                crate::errors::INVALID_OUTPUT.error("process output exceeded its byte budget")
            );
        }
        match child.try_wait() {
            Ok(Some(status)) if status.success() => break Ok(()),
            Ok(Some(status)) => {
                break Err(INVOCATION_FAILED.error(format!("package exited with {status}")));
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(20)),
            Err(error) => break Err(INVOCATION_FAILED.error(error.to_string())),
        }
    };
    if result.is_err() && (token.is_cancelled() || Instant::now() >= deadline) {
        // The invocation control writer and retained native providers poll their cooperative signal.
        let grace = Instant::now() + Duration::from_millis(200);
        while Instant::now() < grace && child.try_wait().ok().flatten().is_none() {
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    child.terminate();
    pump.finish();
    if logs.truncated.load(std::sync::atomic::Ordering::Acquire) && result.is_ok() {
        return Err(crate::errors::INVALID_OUTPUT.error("process output exceeded its byte budget"));
    }
    result.map_err(|error| {
        if runinator_platform::errors::error_code_or_unknown(error.as_ref()) != "FUNC004" {
            return error;
        }
        let diagnostic = logs
            .tail
            .lock()
            .map(|tail| {
                tail.iter()
                    .cloned()
                    .collect::<Vec<_>>()
                    .join("\n")
                    .chars()
                    .take(8192)
                    .collect::<String>()
            })
            .unwrap_or_default();
        if diagnostic.is_empty() {
            error
        } else {
            INVOCATION_FAILED.error(format!("{error}\n{diagnostic}"))
        }
    })
}
