use crate::errors::INVALID_REQUEST;
use runinator_models::runs::ProviderExecutionRequest;
use runinator_platform::{cancellation_token::CancellationToken, errors::SendableError};
use runinator_sandbox::{LineSink, Stream};
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// invocation-scoped SDK process services, executed in the caller's existing boundary.
pub struct InvocationServices {
    pub request: ProviderExecutionRequest,
    pub cancellation: CancellationToken,
    pub deadline: Instant,
    pub sink: Option<Arc<dyn LineSink>>,
    failure: Mutex<Option<SendableError>>,
}

impl InvocationServices {
    pub fn new(
        request: ProviderExecutionRequest,
        sink: Option<Arc<dyn LineSink>>,
        cancellation: CancellationToken,
        deadline: Instant,
    ) -> Self {
        Self {
            request,
            sink,
            cancellation,
            deadline,
            failure: Mutex::new(None),
        }
    }
    pub fn take_failure(&self) -> Option<SendableError> {
        self.failure
            .lock()
            .ok()
            .and_then(|mut failure| failure.take())
    }
    pub fn handle(
        &self,
        frame: &serde_json::Value,
    ) -> Result<(), runinator_platform::errors::SendableError> {
        let id = frame
            .get("id")
            .and_then(|id| id.as_str())
            .filter(|id| id.len() == 32 && id.bytes().all(|byte| byte.is_ascii_hexdigit()))
            .ok_or_else(|| INVALID_REQUEST.error("invalid host request id"))?;
        if frame.get("service").and_then(|service| service.as_str()) != Some("process") {
            return Err(INVALID_REQUEST.error("unknown host service"));
        }
        let argv =
            serde_json::from_value::<Vec<String>>(frame.get("argv").cloned().unwrap_or_default())
                .map_err(|error| INVALID_REQUEST.error(error.to_string()))?;
        if argv.is_empty()
            || argv.len() > 256
            || argv.iter().map(String::len).sum::<usize>() > 256 * 1024
            || argv.iter().any(|argument| argument.contains('\0'))
        {
            return Err(INVALID_REQUEST.error("invalid host process argv"));
        }
        let directory = runinator_platform::filesystem::resolve_working_dir(
            self.request.workspace_path.as_deref(),
            frame.get("cwd").and_then(|cwd| cwd.as_str()),
        )?;
        let overrides = frame
            .get("environment")
            .map(|value| {
                serde_json::from_value::<std::collections::BTreeMap<String, String>>(value.clone())
            })
            .transpose()
            .map_err(|error| INVALID_REQUEST.error(error.to_string()))?
            .unwrap_or_default();
        let remove_environment = frame
            .get("remove_environment")
            .map(|value| serde_json::from_value::<Vec<String>>(value.clone()))
            .transpose()
            .map_err(|error| INVALID_REQUEST.error(error.to_string()))?
            .unwrap_or_default();
        for name in overrides.keys().chain(remove_environment.iter()) {
            if !runinator_platform::validation::is_portable_environment_name(name) {
                return Err(INVALID_REQUEST.error("invalid host environment variable name"));
            }
        }
        if overrides.len() > 128
            || remove_environment.len() > 128
            || overrides.values().any(|value| value.contains('\0'))
            || overrides.values().map(String::len).sum::<usize>() > 256 * 1024
        {
            return Err(INVALID_REQUEST.error("host environment exceeded its budget"));
        }
        let mut environment = invocation_environment(&self.request);
        environment.extend(overrides);
        let result = crate::run_host_process(crate::HostProcessRequest {
            inherit_environment: true,
            argv,
            working_directory: directory,
            environment,
            remove_environment,
            timeout: self
                .deadline
                .saturating_duration_since(std::time::Instant::now()),
            cancellation: self.cancellation.clone(),
            logs: None,
        });
        let value = match result {
            Ok(value) => {
                runinator_models::json!({"protocol": 1, "kind": "host_response", "id": id, "result": value})
            }
            Err(error) => {
                runinator_models::json!({"protocol": 1, "kind": "host_response", "id": id, "error": error.to_string()})
            }
        };
        let parent = std::path::Path::new(&self.request.events_jsonl_path)
            .parent()
            .ok_or_else(|| INVALID_REQUEST.error("host services need an effect work directory"))?;
        let target = parent.join(format!("host-{id}.json"));
        let temporary = parent.join(format!("host-{id}.partial"));
        use std::io::Write;
        let mut output = std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&temporary)
            .map_err(|error| INVALID_REQUEST.error(error.to_string()))?;
        output
            .write_all(value.to_string().as_bytes())
            .map_err(|error| INVALID_REQUEST.error(error.to_string()))?;
        output
            .sync_all()
            .map_err(|error| INVALID_REQUEST.error(error.to_string()))?;
        std::fs::rename(temporary, target).map_err(|error| INVALID_REQUEST.error(error.to_string()))
    }
}

impl LineSink for InvocationServices {
    fn line(&self, stream: Stream, text: &str) {
        if stream == Stream::Stdout
            && let Ok(frame) = serde_json::from_str::<serde_json::Value>(text)
            && frame.get("kind").and_then(|kind| kind.as_str()) == Some("host_request")
        {
            let result = if frame["protocol"] != 1 {
                Err(INVALID_REQUEST.error("unsupported package protocol version"))
            } else {
                self.handle(&frame)
            };
            if let Err(error) = result {
                if let Ok(mut failure) = self.failure.lock() {
                    *failure = Some(error);
                }
                self.cancellation.cancel();
            }
            return;
        }
        if let Some(sink) = &self.sink {
            sink.line(stream, text);
        }
    }
}

/// profile home is a default; explicit profile values and credential injections override it.
pub(crate) fn invocation_environment(
    request: &ProviderExecutionRequest,
) -> std::collections::BTreeMap<String, String> {
    let mut environment = std::collections::BTreeMap::new();
    if let Some(profile) = &request.execution_profile {
        if let Some(home) = &profile.home {
            environment.insert("HOME".into(), home.clone());
        }
        environment.extend(profile.environment.clone());
    }
    environment.extend(request.credential_injections.environment.clone());
    environment
}

#[cfg(test)]
#[path = "invocation_services_tests.rs"]
mod tests;
