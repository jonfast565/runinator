//! the docker backend.

pub mod args;
pub mod pump;

use std::io::Write;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use runinator_platform::{env, process_runner::ProcessTreeGuard};
use uuid::Uuid;

use crate::Result;
use crate::errors::SandboxError;
use crate::runner::{CancelSignal, ContainerRunner, LineSink, Stream};
use crate::spec::{ContainerOutput, ContainerSpec};

/// how often the run loop checks the deadline and the cancel signal.
const POLL_INTERVAL: Duration = Duration::from_millis(100);

/// runs containers through the local `docker` CLI.
///
/// the CLI rather than the daemon API on purpose: it is what is already present wherever runinator
/// runs a container today, it needs no socket permissions beyond what the operator already granted,
/// and the flags it takes are the documented surface rather than a library's rendering of them.
pub struct DockerRunner {
    binary: String,
}

impl Default for DockerRunner {
    fn default() -> Self {
        Self::new()
    }
}

impl DockerRunner {
    /// extract a trusted runner binary without executing the image or mounting invocation data.
    pub fn extract_runner(
        &self,
        image: &str,
        destination: &std::path::Path,
        timeout: Duration,
        cancel: &dyn CancelSignal,
    ) -> Result<()> {
        let started = Instant::now();
        let image = self.image_identity(image, timeout, cancel)?;
        let name = format!("runinator-runner-{}", Uuid::new_v4());
        let create = self.command_output(
            &[
                "create".into(),
                "--name".into(),
                name.clone(),
                "--".into(),
                image,
                "true".into(),
            ],
            timeout.saturating_sub(started.elapsed()),
            cancel,
        );
        if let Err(error) = create {
            self.force_remove(&name);
            return Err(error);
        }
        let result = self
            .command_output(
                &[
                    "cp".into(),
                    format!("{name}:/usr/local/bin/runinator-package-runner"),
                    destination.to_string_lossy().into_owned(),
                ],
                timeout.saturating_sub(started.elapsed()),
                cancel,
            )
            .map(|_| ());
        self.force_remove(&name);
        result
    }
    pub fn new() -> Self {
        Self {
            // podman is argv-compatible for everything used here, so an operator can point at it.
            binary: env::string("RUNINATOR_CONTAINER_BINARY").unwrap_or_else(|| "docker".into()),
        }
    }

    pub fn with_binary(binary: impl Into<String>) -> Self {
        Self {
            binary: binary.into(),
        }
    }

    /// true when the container runtime answers at all. callers use this to fail a dispatch with a
    /// clear reason rather than a mangled spawn error.
    pub fn available(&self) -> bool {
        self.command_output(
            &["version".into()],
            Duration::from_secs(5),
            &crate::never_cancelled(),
        )
        .is_ok()
    }

    fn force_remove(&self, container_name: &str) {
        let _ = self.command_output(
            &args::remove_args(container_name),
            Duration::from_secs(5),
            &crate::never_cancelled(),
        );
    }
}

impl ContainerRunner for DockerRunner {
    fn backend(&self) -> &'static str {
        "docker"
    }
    fn run(
        &self,
        spec: &ContainerSpec,
        logs: Option<Arc<dyn LineSink>>,
        cancel: &dyn CancelSignal,
    ) -> Result<ContainerOutput> {
        self.run_container(spec, logs, cancel, None)
            .map(|(output, _)| output)
    }
}

impl DockerRunner {
    fn run_container(
        &self,
        spec: &ContainerSpec,
        logs: Option<Arc<dyn LineSink>>,
        cancel: &dyn CancelSignal,
        preparation_tag: Option<&str>,
    ) -> Result<(ContainerOutput, String)> {
        if spec.image.trim().is_empty() {
            return Err(SandboxError::InvalidSpec("image must not be empty".into()));
        }
        let container_name = format!("{}-{}", spec.name_prefix, Uuid::new_v4());
        let started = Instant::now();

        let mut command = Command::new(&self.binary);
        let mut child = ProcessTreeGuard::spawn(
            command
                .args(args::run_args_with_preparation(
                    spec,
                    &container_name,
                    preparation_tag,
                ))
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped()),
        )
        .map_err(|err| {
            SandboxError::RuntimeUnavailable(format!("failed to start {}: {err}", self.binary))
        })?;

        // the pumps start before stdin is written and before the wait loop: both streams have to be
        // draining for the whole life of the container, not just after it is expected to be done.
        let stdout = child.stdout.take().map(|stdout| {
            pump::spawn(
                stdout,
                Stream::Stdout,
                spec.limits.max_output_bytes,
                logs.clone(),
            )
        });
        let stderr = child.stderr.take().map(|stderr| {
            pump::spawn(
                stderr,
                Stream::Stderr,
                spec.limits.max_output_bytes,
                logs.clone(),
            )
        });

        let input = finish_stdin(&mut child, spec.stdin.clone());

        let exit = self.wait(&mut child, spec, cancel, &container_name, started);
        child.terminate();
        if let Some(input) = input {
            let _ = input.join();
        }

        // join both pumps before propagating a wait error so cleanup still drains both streams.
        let stdout = join_output(stdout);
        let stderr = join_output(stderr);
        let exit_code = exit?;

        Ok((
            ContainerOutput {
                exit_code,
                stdout: stdout.text,
                stderr: stderr.text,
                stdout_truncated: stdout.truncated,
                stderr_truncated: stderr.truncated,
                duration: started.elapsed(),
            },
            container_name,
        ))
    }
}

impl DockerRunner {
    // poll for exit, the deadline, and cancellation. the deadline is enforced here rather than
    // handed to the container, because a payload that ignores its own timeout is exactly the case
    // this has to survive.
    fn wait(
        &self,
        child: &mut ProcessTreeGuard,
        spec: &ContainerSpec,
        cancel: &dyn CancelSignal,
        container_name: &str,
        started: Instant,
    ) -> Result<i32> {
        let timeout = spec.limits.timeout;
        loop {
            if cancel.is_cancelled() {
                self.abort(child, container_name);
                return Err(SandboxError::Cancelled);
            }
            if started.elapsed() >= timeout {
                self.abort(child, container_name);
                return Err(SandboxError::TimedOut(timeout.as_secs()));
            }
            match child.try_wait() {
                Ok(Some(status)) => return Ok(status.code().unwrap_or(-1)),
                Ok(None) => thread::sleep(POLL_INTERVAL),
                Err(err) => {
                    self.abort(child, container_name);
                    return Err(SandboxError::Io(format!(
                        "failed to wait for docker: {err}"
                    )));
                }
            }
        }
    }

    // Killing the CLI client does not stop the container it started, so the removal is what
    // actually ends the run; without it an aborted execution keeps consuming the limits it was
    // given until it finishes on its own.
    fn abort(&self, child: &mut ProcessTreeGuard, container_name: &str) {
        self.force_remove(container_name);
        child.terminate();
    }
}

// dropping our end signals eof, including when no input was supplied.
fn finish_stdin(child: &mut Child, input: Option<Vec<u8>>) -> Option<JoinHandle<()>> {
    let mut handle = child.stdin.take()?;
    input.map(|input| {
        thread::spawn(move || {
            let _ = handle.write_all(&input);
        })
    })
}

fn join_output(handle: Option<JoinHandle<pump::Drained>>) -> pump::Drained {
    handle
        .and_then(|handle| handle.join().ok())
        .unwrap_or_default()
}

#[cfg(test)]
#[path = "mod_tests.rs"]
mod tests;

impl DockerRunner {
    /// Preserve a successful preparation filesystem as an immutable image, then remove the builder.
    pub fn prepare_image(
        &self,
        spec: &ContainerSpec,
        tag: &str,
        logs: Option<Arc<dyn LineSink>>,
        cancel: &dyn CancelSignal,
    ) -> Result<(ContainerOutput, Option<String>)> {
        let started = Instant::now();
        validate_preparation_tag(tag)?;
        let (output, name) = self.run_container(spec, logs, cancel, Some(tag))?;
        let image = if output.succeeded() && !output.stdout_truncated && !output.stderr_truncated {
            self.command_output(
                &["commit".into(), name.clone(), tag.into()],
                spec.limits.timeout.saturating_sub(started.elapsed()),
                cancel,
            )
            .and_then(validate_image_id)
            .map(Some)
        } else {
            Ok(None)
        };
        self.force_remove(&name);
        if image.is_err() {
            let _ = self.remove_image(tag);
        }
        Ok((output, image?))
    }

    pub fn image_size(
        &self,
        image: &str,
        timeout: Duration,
        cancel: &dyn CancelSignal,
    ) -> Result<u64> {
        self.command_output(
            &[
                "image".into(),
                "inspect".into(),
                "--format".into(),
                "{{.Size}}".into(),
                image.into(),
            ],
            timeout,
            cancel,
        )?
        .trim()
        .parse()
        .map_err(|_| {
            SandboxError::InvalidSpec("container runtime returned an invalid image size".into())
        })
    }
    pub fn image_exists(
        &self,
        image: &str,
        timeout: Duration,
        cancel: &dyn CancelSignal,
    ) -> Result<bool> {
        // Probe one image so an unrelated large local image inventory cannot exceed the budget.
        // If inspect fails, confirm the daemon still answers before treating the image as absent.
        let started = Instant::now();
        match self.command_output(
            &[
                "image".into(),
                "inspect".into(),
                "--format".into(),
                "{{.Id}}".into(),
                "--".into(),
                image.into(),
            ],
            timeout,
            cancel,
        ) {
            Ok(identity) => validate_image_id(identity).map(|_| true),
            Err(SandboxError::RuntimeUnavailable(_)) => {
                self.command_output(
                    &["version".into()],
                    timeout.saturating_sub(started.elapsed()),
                    cancel,
                )?;
                Ok(false)
            }
            Err(error) => Err(error),
        }
    }
    /// Remove only our cache tag; other cache entries or external containers retain their references.
    pub fn remove_image(&self, tag: &str) -> Result<()> {
        validate_preparation_tag(tag)?;
        self.command_output(
            &["image".into(), "rm".into(), tag.into()],
            Duration::from_secs(5),
            &crate::never_cancelled(),
        )
        .map(|_| ())
    }

    /// Recover interrupted builders while their cache entry is exclusively leased.
    pub fn remove_preparation_builders(&self, tag: &str) -> Result<()> {
        validate_preparation_tag(tag)?;
        let started = Instant::now();
        let timeout = Duration::from_secs(5);
        let builders = self.command_output(
            &[
                "ps".into(),
                "--all".into(),
                "--quiet".into(),
                "--no-trunc".into(),
                "--filter".into(),
                format!("label=runinator.prepared-tag={tag}"),
            ],
            timeout,
            &crate::never_cancelled(),
        )?;
        let mut arguments = vec!["rm".into(), "-f".into(), "--".into()];
        for identity in builders
            .lines()
            .map(str::trim)
            .filter(|identity| !identity.is_empty())
        {
            if identity.len() != 64 || !identity.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                return Err(SandboxError::InvalidSpec(
                    "invalid managed builder ID".into(),
                ));
            }
            arguments.push(identity.into());
        }
        if arguments.len() == 3 {
            return Ok(());
        }
        self.command_output(
            &arguments,
            timeout.saturating_sub(started.elapsed()),
            &crate::never_cancelled(),
        )
        .map(|_| ())
    }

    /// Resolve and pin the local immutable image ID before computing a preparation cache key.
    pub fn image_identity(
        &self,
        image: &str,
        timeout: Duration,
        cancel: &dyn CancelSignal,
    ) -> Result<String> {
        let started = Instant::now();
        let inspect = vec![
            "image".into(),
            "inspect".into(),
            "--format".into(),
            "{{.Id}}".into(),
            "--".into(),
            image.into(),
        ];
        if let Ok(identity) = self.command_output(&inspect, timeout, cancel) {
            return validate_image_id(identity);
        }
        self.command_output(
            &["pull".into(), "--".into(), image.into()],
            timeout.saturating_sub(started.elapsed()),
            cancel,
        )?;
        validate_image_id(self.command_output(
            &inspect,
            timeout.saturating_sub(started.elapsed()),
            cancel,
        )?)
    }

    fn command_output(
        &self,
        arguments: &[String],
        timeout: Duration,
        cancel: &dyn CancelSignal,
    ) -> Result<String> {
        if cancel.is_cancelled() {
            return Err(SandboxError::Cancelled);
        }
        if timeout.is_zero() {
            return Err(SandboxError::TimedOut(0));
        }
        let started = Instant::now();
        let mut command = Command::new(&self.binary);
        let mut child = ProcessTreeGuard::spawn(
            command
                .args(arguments)
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::null()),
        )
        .map_err(|error| SandboxError::RuntimeUnavailable(error.to_string()))?;
        let stdout = child
            .stdout
            .take()
            .map(|output| pump::spawn(output, Stream::Stdout, 64 * 1024, None));
        let result = loop {
            if cancel.is_cancelled() {
                break Err(SandboxError::Cancelled);
            }
            if started.elapsed() >= timeout {
                break Err(SandboxError::TimedOut(timeout.as_secs()));
            }
            match child.try_wait() {
                Ok(Some(status)) if status.success() => break Ok(()),
                Ok(Some(status)) => {
                    break Err(SandboxError::RuntimeUnavailable(format!(
                        "container command exited with {status}"
                    )));
                }
                Ok(None) => thread::sleep(POLL_INTERVAL),
                Err(error) => break Err(SandboxError::Io(error.to_string())),
            }
        };
        child.terminate();
        let output = join_output(stdout);
        result?;
        if output.truncated {
            return Err(SandboxError::InvalidSpec(
                "container metadata exceeds its byte budget".into(),
            ));
        }
        Ok(output.text)
    }
}
fn validate_preparation_tag(tag: &str) -> Result<()> {
    let Some(identity) = tag.strip_prefix("runinator-package-prepared:") else {
        return Err(SandboxError::InvalidSpec(
            "invalid managed image tag".into(),
        ));
    };
    if identity.len() != 80
        || !identity
            .bytes()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'))
    {
        return Err(SandboxError::InvalidSpec(
            "invalid managed image tag".into(),
        ));
    }
    Ok(())
}

fn validate_image_id(identity: String) -> Result<String> {
    let identity = identity.trim();
    if identity.len() != 71
        || !identity.starts_with("sha256:")
        || !identity[7..].bytes().all(|byte| byte.is_ascii_hexdigit())
    {
        return Err(SandboxError::InvalidSpec(format!(
            "container runtime returned an invalid image ID: {:?}",
            identity.chars().take(256).collect::<String>()
        )));
    }
    Ok(identity.to_string())
}
