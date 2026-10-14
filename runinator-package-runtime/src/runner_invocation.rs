use crate::{InvocationRequest, InvocationServices, errors::INVALID_REQUEST};
use runinator_platform::{cancellation_token::CancellationToken, errors::SendableError};
use runinator_sandbox::LineSink;
use std::{
    collections::{BTreeMap, VecDeque},
    process::Command,
    sync::{Arc, Mutex, atomic::AtomicBool},
    time::Instant,
};

/// internal runner protocol; credentials are staged only in the invocation's private directory.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct RunnerInvocation {
    pub protocol: u8,
    pub command: Vec<String>,
    pub environment: BTreeMap<String, String>,
    pub request: InvocationRequest,
    pub timeout_millis: u64,
}

impl RunnerInvocation {
    pub fn run(
        &self,
        sink: Option<Arc<dyn LineSink>>,
        token: CancellationToken,
    ) -> Result<(), SendableError> {
        if self.protocol != 1
            || self.command.is_empty()
            || self.command[0].is_empty()
            || self.timeout_millis == 0
            || self.command.iter().any(|argument| argument.contains('\0'))
        {
            return Err(INVALID_REQUEST.error("invalid invocation runner protocol"));
        }
        let deadline = Instant::now() + std::time::Duration::from_millis(self.timeout_millis);
        let host = self
            .request
            .context
            .get("request")
            .map(|value| value.decode())
            .transpose()
            .map_err(|error| INVALID_REQUEST.error(error.to_string()))?;
        let services = host.map(|request| {
            Arc::new(InvocationServices::new(
                request,
                sink.clone(),
                token.clone(),
                deadline,
            ))
        });
        let logs = Arc::new(crate::runtime::process_logs::ProcessLogs {
            sink: services
                .as_ref()
                .map(|services| services.clone() as Arc<dyn LineSink>)
                .or(sink),
            tail: Mutex::new(VecDeque::new()),
            capture: Mutex::new(None),
            truncated: AtomicBool::new(false),
        });
        let mut command = Command::new(&self.command[0]);
        command
            .args(&self.command[1..])
            .envs(&self.environment)
            .current_dir(&self.request.package_path);
        let finished = std::sync::atomic::AtomicBool::new(false);
        let signal = self
            .request
            .context
            .get("request")
            .and_then(|value| value.get("events_jsonl_path"))
            .and_then(|value| value.as_str())
            .filter(|path| !path.is_empty())
            .and_then(|path| std::path::Path::new(path).parent())
            .map(|parent| parent.join("cancel.signal"));
        let result = std::thread::scope(|scope| {
            if let Some(signal) = signal {
                let token = &token;
                let finished = &finished;
                scope.spawn(move || {
                    while !finished.load(std::sync::atomic::Ordering::Acquire) {
                        if signal.exists() {
                            token.cancel();
                            break;
                        }
                        std::thread::sleep(std::time::Duration::from_millis(20));
                    }
                });
            }
            let result = crate::runtime::host_process::run(&mut command, logs, deadline, &token);
            finished.store(true, std::sync::atomic::Ordering::Release);
            result
        });
        if let Some(error) = services
            .as_ref()
            .and_then(|services| services.take_failure())
        {
            return Err(error);
        }
        result.map_err(|error| {
            if runinator_platform::errors::error_code_or_unknown(error.as_ref()) == "FUNC004"
                && let Some(directory) = self
                    .environment
                    .get("RUNINATOR_OUTPUT")
                    .and_then(|path| std::path::Path::new(path).parent())
            {
                return crate::runtime::reported_error(directory).unwrap_or(error);
            }
            error
        })
    }
}
