use crate::errors::TRANSFER;
use k8s_openapi::api::core::v1::Pod;
use kube::Api;
use runinator_package_runtime::ContainerPaths;
use runinator_platform::{cancellation_token::CancellationToken, errors::SendableError};
use runinator_sandbox::{LineSink, Stream};
use std::{fs, path::PathBuf, sync::Arc, time::Instant};

pub(crate) struct ExecutionLogs {
    pub pods: Api<Pod>,
    pub pod: String,
    pub paths: Arc<ContainerPaths>,
    pub deadline: Instant,
    pub token: CancellationToken,
    pub bytes: usize,
    pub budget: usize,
    pub completed: bool,
}
impl ExecutionLogs {
    pub async fn line(&mut self, line: &str) -> Result<(), SendableError> {
        self.bytes = self.bytes.saturating_add(line.len().saturating_add(1));
        if self.bytes > self.budget {
            return Err(runinator_package_runtime::errors::INVALID_OUTPUT
                .error("Kubernetes logs exceeded byte budget"));
        }
        if let Ok(frame) = serde_json::from_str::<serde_json::Value>(line)
            && frame["runner_protocol"] == 1
            && frame["kind"] == "complete"
        {
            self.completed = true;
            return Ok(());
        }
        let (stream, text) = decode_log(line)?;
        if stream == Stream::Stdout
            && let Ok(frame) = serde_json::from_str::<serde_json::Value>(&text)
            && frame["protocol"] == 1
            && frame["kind"] == "event"
            && frame["event"]["type"] == "artifact"
        {
            let uri = frame["event"]["uri"]
                .as_str()
                .ok_or_else(|| TRANSFER.error("artifact has no URI"))?;
            let remote = uri.strip_prefix("file://").unwrap_or(uri);
            let local = self.paths.to_host(remote);
            if local == remote {
                return Err(TRANSFER.error("artifact is outside invocation mounts"));
            }
            let target = PathBuf::from(local);
            // Validate the destination against the worker's invocation root before writing.
            let (base, _) = self
                .paths
                .mounts()
                .iter()
                .find(|(_, path)| remote.starts_with(&format!("{path}/")))
                .ok_or_else(|| TRANSFER.error("artifact is outside invocation mounts"))?;
            let relative = target
                .strip_prefix(base)
                .map_err(|error| TRANSFER.error(error))?;
            let target = runinator_platform::filesystem::ConfinedRoot::new(base)?
                .resolve_for_write(relative)?;
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)?;
            }
            crate::exec_session::ExecSession::new(
                &self.pods,
                &self.pod,
                self.deadline,
                &self.token,
            )
            .run(
                &[
                    "/usr/local/bin/runinator-package-runner".into(),
                    "read".into(),
                    remote.into(),
                ],
                None,
                &target,
                1024 * 1024 * 1024,
            )
            .await?;
        }
        self.paths.line(stream, &text);
        Ok(())
    }
}

#[cfg(test)]
#[path = "execution_logs_tests.rs"]
mod tests;

pub(crate) fn decode_log(line: &str) -> Result<(Stream, String), SendableError> {
    if let Ok(frame) = serde_json::from_str::<serde_json::Value>(line)
        && frame.get("runner_protocol").is_some()
    {
        if frame["runner_protocol"] != 1 {
            return Err(TRANSFER.error("unsupported runner log protocol"));
        }
        let stream = match frame["stream"].as_str() {
            Some("stdout") => Stream::Stdout,
            Some("stderr") => Stream::Stderr,
            _ => return Err(TRANSFER.error("invalid runner log stream")),
        };
        return Ok((
            stream,
            frame["line"]
                .as_str()
                .ok_or_else(|| TRANSFER.error("runner log has no line"))?
                .into(),
        ));
    }
    Ok((Stream::Stdout, line.into()))
}
