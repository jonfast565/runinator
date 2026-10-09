//! Native adapter transport; orchestration only supplies the frozen poll and profile.
use runinator_models::{execution_profiles::MaterializedExecutionProfile, value::Value};
use runinator_platform::{
    cancellation_token::CancellationToken,
    env,
    process_runner::{NativeProcessRunner, ProcessFailure, ProcessRequest, ProcessRunner},
};
use std::time::Duration;

pub(crate) struct AdapterPoll {
    pub input: Value,
    pub profile: MaterializedExecutionProfile,
    pub timeout: Duration,
    pub cancellation: CancellationToken,
}

impl AdapterPoll {
    pub async fn execute(self) -> Result<Value, String> {
        let span = tracing::Span::current();
        tokio::task::spawn_blocking(move || {
            let _guard = span.enter();
            self.run(&NativeProcessRunner)
        })
        .await
        .map_err(|error| format!("adapter runner task failed: {error}"))?
    }

    fn run(&self, runner: &dyn ProcessRunner) -> Result<Value, String> {
        if self.cancellation.is_cancelled() {
            return Err("adapter poll canceled".into());
        }
        let input = &self.input;
        let profile = &self.profile;
        let kind = input
            .get("kind")
            .and_then(Value::as_str)
            .filter(|value| !value.is_empty())
            .ok_or_else(|| "adapter poll kind is missing".to_string())?;
        let request = input
            .get("request")
            .ok_or_else(|| "adapter poll request is missing".to_string())?;
        let directory = tempfile::tempdir().map_err(|error| error.to_string())?;
        let request_path = directory.path().join("request.json");
        let response_path = directory.path().join("response.json");
        std::fs::write(
            &request_path,
            serde_json::to_vec(request).map_err(|error| error.to_string())?,
        )
        .map_err(|error| error.to_string())?;
        // the override is filtered like the two fallbacks below it. an env var naming a path that no
        // longer exists used to win anyway, and the spawn then failed with a bare "no such file"
        // rather than falling through to the binary that shipped beside this worker.
        let executable = env::path("RUNINATOR_ADAPTER_RUNNER_PATH")
            .filter(|path| path.is_file())
            .or_else(|| {
                std::env::current_exe()
                    .ok()
                    .and_then(|path| {
                        path.parent()
                            .map(|parent| parent.join("runinator-adapter-host"))
                    })
                    .filter(|path| path.is_file())
            })
            .or_else(|| {
                std::env::current_exe()
                    .ok()
                    .and_then(|path| {
                        path.parent()?.parent().map(|contents| {
                            contents.join("Resources").join("runinator-adapter-host")
                        })
                    })
                    .filter(|path| path.is_file())
            })
            .unwrap_or_else(|| std::path::PathBuf::from("runinator-adapter-host"));
        // which binary answered decides which event streams a poll can produce, and three resolution
        // steps mean it is not always the one that shipped with the engine. naming it at spawn is what
        // makes a stale host visible in the worker log instead of only in a short batch.
        tracing::debug!(kind, runner = %executable.display(), "spawning the adapter host");
        let mut command = std::process::Command::new(executable);
        command
            .arg("--poll-once")
            .arg(kind)
            .arg(&request_path)
            .arg(&response_path)
            .env_remove("GH_TOKEN")
            .env_remove("GITHUB_TOKEN")
            .env("GH_PROMPT_DISABLED", "1")
            .env("GH_PAGER", "cat")
            .env("NO_COLOR", "1");
        runinator_provider_support::apply_execution_profile(&mut command, Some(profile));
        let output = runner
            .run(ProcessRequest {
                command: &mut command,
                input: None,
                timeout: self.timeout,
                cancellation: &self.cancellation,
                sink: None,
            })
            .map_err(|error| match error {
                ProcessFailure::Canceled => "adapter poll canceled".into(),
                ProcessFailure::TimedOut => format!(
                    "adapter poll timed out after {} seconds",
                    self.timeout.as_secs()
                ),
                error => format!("adapter runner failed: {error}"),
            })?;
        if !output.status.success() {
            let stderr = &output.output.stderr;
            return Err(format!("adapter runner failed: {}", stderr.trim()));
        }
        let bytes = runinator_platform::filesystem::read_file_limited(&response_path, 1024 * 1024)
            .map_err(|error| match error {
                runinator_platform::filesystem::FileError::ReadLimitBefore
                | runinator_platform::filesystem::FileError::ReadLimitDuring => {
                    "adapter runner response exceeds 1 MiB".into()
                }
                error => format!("adapter runner produced no response: {error}"),
            })?;
        serde_json::from_slice(&bytes).map_err(|error| format!("invalid adapter response: {error}"))
    }
}
#[cfg(test)]
#[path = "adapter_poll_tests.rs"]
mod tests;
