#[allow(unused_imports)]
use super::*;

pub(super) struct EventSink {
    pub sink: Option<Arc<dyn ProviderEventSink>>,
    pub request: ProviderExecutionRequest,
    pub cancellation: CancellationToken,
    pub deadline: std::time::Instant,
    pub failure: Arc<std::sync::Mutex<Option<SendableError>>>,
    pub allow_host_process: bool,
}

impl LineSink for EventSink {
    fn line(&self, stream: Stream, text: &str) {
        if stream == Stream::Stdout
            && let Ok(frame) = serde_json::from_str::<serde_json::Value>(text)
            && frame.get("protocol").is_some()
        {
            if let Err(error) = self.frame(&frame) {
                if let Ok(mut failure) = self.failure.lock() {
                    *failure = Some(error);
                }
                self.cancellation.cancel();
            }
            return;
        }
        self.emit(ProviderExecutionEvent::Chunk {
            stream: stream.as_str().to_string(),
            content: text.to_string(),
        });
    }
}

impl EventSink {
    fn emit(&self, event: ProviderExecutionEvent) {
        if let Some(sink) = &self.sink {
            sink.emit(event);
        }
    }

    fn frame(&self, frame: &serde_json::Value) -> Result<(), SendableError> {
        if frame.get("protocol").and_then(|version| version.as_u64()) != Some(1) {
            return Err(INVALID_REQUEST.error("unsupported package protocol version"));
        }
        match frame.get("kind").and_then(|kind| kind.as_str()) {
            Some("host_request") => self.host_request(frame),
            Some("event") => {
                let event = serde_json::from_value(
                    frame
                        .get("event")
                        .cloned()
                        .ok_or_else(|| INVALID_REQUEST.error("event frame has no event"))?,
                )
                .map_err(|error| INVALID_REQUEST.error(error.to_string()))?;
                self.emit(event);
                Ok(())
            }
            _ => Err(INVALID_REQUEST.error("unsupported package protocol frame")),
        }
    }

    fn host_request(
        &self,
        frame: &serde_json::Value,
    ) -> Result<(), runinator_platform::errors::SendableError> {
        if !self.allow_host_process {
            return Err(
                INVALID_REQUEST.error("host-process services require a host package runtime")
            );
        }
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
        let directory = runinator_provider_support::resolve_working_dir(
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
        let mut environment = self
            .request
            .execution_profile
            .as_ref()
            .map(|profile| profile.environment.clone())
            .unwrap_or_default();
        if let Some(home) = self
            .request
            .execution_profile
            .as_ref()
            .and_then(|profile| profile.home.as_ref())
        {
            environment.insert("HOME".into(), home.clone());
        }
        environment.extend(self.request.credential_injections.environment.clone());
        environment.extend(overrides);
        let result = runinator_package_runtime::run_host_process(
            runinator_package_runtime::HostProcessRequest {
                argv,
                working_directory: directory,
                environment,
                remove_environment,
                timeout: self
                    .deadline
                    .saturating_duration_since(std::time::Instant::now()),
                cancellation: self.cancellation.clone(),
                logs: None,
            },
        );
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
