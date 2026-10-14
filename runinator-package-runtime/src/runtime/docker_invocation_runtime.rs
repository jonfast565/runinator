use super::{
    CONTEXT_FILE, INPUT_FILE, InvocationOutcome, InvocationRuntime, OUTPUT_FILE, PACKAGE_DIR,
    RUNTIME_DIR, container_paths::ContainerPaths, limits_for, map_sandbox_error,
    prepared_package::PreparedPackage, read_output_value, staging_dir, tail,
};
use crate::{
    InvocationRequest,
    errors::{INVALID_OUTPUT, INVOCATION_FAILED, PACKAGE_UNREADABLE},
};
use runinator_platform::{cancellation_token::CancellationToken, errors::SendableError};
use runinator_sandbox::{ContainerRunner, ContainerSpec, DockerRunner, LineSink, Mount};
use std::{fs, sync::Arc, time::Instant};

pub struct DockerInvocationRuntime {
    pub(super) runner: DockerRunner,
}
impl Default for DockerInvocationRuntime {
    fn default() -> Self {
        Self::new()
    }
}
impl DockerInvocationRuntime {
    pub fn new() -> Self {
        Self {
            runner: DockerRunner::new(),
        }
    }
    pub fn available(&self) -> bool {
        self.runner.available()
    }

    pub(super) fn prepare(
        &self,
        request: &InvocationRequest,
        logs: Option<Arc<dyn LineSink>>,
        deadline: Instant,
        token: &CancellationToken,
    ) -> Result<(PreparedPackage, String), SendableError> {
        crate::preparation_observer::observe_resolution(request, token, deadline, || {
            let logs = super::preparation_logs::diagnostic_sink(logs);
            let version = crate::adapter_for(&request.runtime.runtime)
                .map(|(_, version)| version)
                .unwrap_or_default();
            let adapter = crate::languages::adapter_for_request(request)?;
            let image = request
                .runtime
                .image
                .as_ref()
                .filter(|image| !image.trim().is_empty())
                .cloned()
                .unwrap_or_else(|| crate::languages::image_for(adapter, &version));
            if image.trim().is_empty() {
                return Err(crate::errors::INVALID_REQUEST
                    .error("custom container runtimes require an explicit image"));
            }
            let cancel = || token.is_cancelled();
            let identity = self
                .runner
                .image_identity(
                    &image,
                    deadline.saturating_duration_since(Instant::now()),
                    &cancel,
                )
                .map_err(|error| map_sandbox_error(error, &request.handler))?;
            let prepared = PreparedPackage::prepare_with(
                request,
                &identity,
                deadline,
                token,
                |environment| {
                    let Ok(bytes) = fs::read(environment.join(".container-image")) else {
                        return false;
                    };
                    let Ok(info) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
                        return false;
                    };
                    info["id"].as_str().is_some_and(|id| {
                        self.runner
                            .image_exists(
                                id,
                                deadline.saturating_duration_since(Instant::now()),
                                &cancel,
                            )
                            .unwrap_or(false)
                    })
                },
                |environment| {
                    fs::create_dir_all(environment.join("adapter")).map_err(unreadable)?;
                    let mut commands = Vec::new();
                    if request.runtime.image.is_none() && let Some(runtime) = runinator_models::foreign_language_runtime::ForeignLanguageRuntime::for_language(adapter.family()) {
                commands.extend(runtime.prepare.iter().map(|command| command.iter().map(|argument| argument.to_string()).collect::<Vec<_>>()));
            }
                    if adapter.family() == "python" {
                        commands.push(vec![
                            "python".into(),
                            "-m".into(),
                            "venv".into(),
                            "/environment/venv".into(),
                        ]);
                        if request.package_path.join("requirements.lock").is_file() {
                            commands.push(vec![
                                "/environment/venv/bin/python".into(),
                                "-m".into(),
                                "pip".into(),
                                "install".into(),
                                "--require-hashes".into(),
                                "--no-input".into(),
                                "-r".into(),
                                "/package/requirements.lock".into(),
                            ]);
                        }
                    }
                    commands.extend(adapter.container_preparation());
                    commands.extend(
                        request
                            .runtime
                            .prepare
                            .iter()
                            .map(|command| expand(command, &request.handler)),
                    );
                    if request.runtime.command.is_empty() || adapter.family() == "python" {
                        adapter.stage(
                            &request.package_path,
                            &request.handler,
                            &environment.join("adapter"),
                            "/environment/adapter",
                        )?;
                        let mut compilation =
                            adapter.preparation("/environment/adapter", "/environment");
                        for command in &mut compilation {
                            super::apply_build_toolchain(request, command)?;
                        }
                        if request.runtime.command.is_empty() {
                            commands.extend(compilation);
                        }
                    }
                    if commands.is_empty() {
                        save_image_info(
                            environment,
                            &serde_json::json!({"id":identity,"tag":null,"size_bytes":0}),
                        )?;
                        return Ok(());
                    }
                    let shell = commands
                        .iter()
                        .map(|command| {
                            command
                                .iter()
                                .map(|argument| shell_quote(argument))
                                .collect::<Vec<_>>()
                                .join(" ")
                        })
                        .collect::<Vec<_>>()
                        .join("; ");
                    let shell = if shell.is_empty() { "true" } else { &shell };
                    let command = vec![
                        "sh".into(),
                        "-c".into(),
                        format!("set -eu; umask 000; {shell}; chmod -R a+rwX /environment"),
                    ];
                    let tag = super::prepared_package::image_tag(environment)?;
                    save_image_info(
                        environment,
                        &serde_json::json!({"id":null,"tag":tag,"size_bytes":0}),
                    )?;
                    let mut spec = base_spec(request, &identity)?
                        .with_command(command)
                        .with_mount(Mount::writable(environment, "/environment"))
                        .with_env("RUNINATOR_PACKAGE", PACKAGE_DIR)
                        .with_env("RUNINATOR_ENVIRONMENT", "/environment")
                        .with_env("HOME", "/environment")
                        .with_env("CARGO_HOME", "/environment/cargo-cache")
                        .with_env("DOTNET_CLI_HOME", "/environment")
                        .with_env("GOCACHE", "/environment/go-cache")
                        .with_env("PYTHONDONTWRITEBYTECODE", "1");
                    spec.working_dir = Some(
                        if request.runtime.command.is_empty() {
                            "/environment/adapter"
                        } else {
                            PACKAGE_DIR
                        }
                        .into(),
                    );
                    spec.limits.timeout = deadline.saturating_duration_since(Instant::now());
                    spec.limits.user = Some("0:0".into());
                    spec.limits.read_only_root = false;
                    spec.limits.add_capabilities =
                        ["CHOWN", "DAC_OVERRIDE", "FOWNER", "SETGID", "SETUID"]
                            .iter()
                            .map(|capability| capability.to_string())
                            .collect();
                    let (result, prepared_image) = self
                        .runner
                        .prepare_image(&spec, &tag, logs.clone(), &cancel)
                        .map_err(|error| map_sandbox_error(error, &request.handler))?;
                    check_result(&result, &request.handler)?;
                    let prepared_image = prepared_image.ok_or_else(|| {
                        INVOCATION_FAILED.error("container preparation did not produce an image")
                    })?;
                    let size = self
                        .runner
                        .image_size(
                            &prepared_image,
                            deadline.saturating_duration_since(Instant::now()),
                            &cancel,
                        )
                        .map_err(|error| map_sandbox_error(error, &request.handler))?;
                    save_image_info(
                        environment,
                        &serde_json::json!({"id":prepared_image,"tag":tag,"size_bytes":size}),
                    )?;
                    Ok(())
                },
            )?;
            let info: serde_json::Value = serde_json::from_slice(
                &fs::read(prepared.directory.join(".container-image")).map_err(unreadable)?,
            )
            .map_err(|error| PACKAGE_UNREADABLE.error(error.to_string()))?;
            let image = info["id"]
                .as_str()
                .ok_or_else(|| PACKAGE_UNREADABLE.error("prepared image ID is missing"))?
                .to_string();
            Ok((prepared, image))
        })
    }
}

impl InvocationRuntime for DockerInvocationRuntime {
    fn name(&self) -> &'static str {
        "container"
    }
    fn invoke(
        &self,
        request: &InvocationRequest,
        logs: Option<Arc<dyn LineSink>>,
        token: CancellationToken,
    ) -> Result<InvocationOutcome, SendableError> {
        request
            .runtime
            .validate()
            .map_err(|error| crate::errors::INVALID_REQUEST.error(error.to_string()))?;
        let started = Instant::now();
        let deadline = started + std::time::Duration::from_secs(request.effective_timeout_secs());
        let (prepared, image) = self.prepare(request, logs.clone(), deadline, &token)?;
        let adapter = crate::languages::adapter_for_request(request)?;
        let paths = Arc::new(ContainerPaths::new(request, logs)?);
        let runtime = staging_dir(&request.package_path)?;
        super::prepare_payload(&runtime, &paths.request(request)?)?;
        let mut command = if request.runtime.command.is_empty() {
            adapter.prepared_command("/environment/adapter", "/environment")
        } else {
            expand(&request.runtime.command, &request.handler)
        };
        super::apply_run_toolchain(request, &mut command)?;
        if command
            .first()
            .is_some_and(|executable| executable == "python")
        {
            command[0] = "/environment/venv/bin/python".into();
        }
        let mut spec = paths.apply(
            base_spec(request, &image)?
                .with_command(command)
                .with_mount(Mount::read_only(&prepared.directory, "/environment"))
                .with_mount(Mount::writable(runtime.path(), RUNTIME_DIR))
                .with_env("RUNINATOR_PACKAGE", PACKAGE_DIR)
                .with_env("RUNINATOR_HANDLER", &request.handler)
                .with_env("RUNINATOR_INPUT", format!("{RUNTIME_DIR}/{INPUT_FILE}"))
                .with_env("RUNINATOR_CONTEXT", format!("{RUNTIME_DIR}/{CONTEXT_FILE}"))
                .with_env("RUNINATOR_OUTPUT", format!("{RUNTIME_DIR}/{OUTPUT_FILE}"))
                .with_env("RUNINATOR_ENVIRONMENT", "/environment")
                .with_env("PYTHONDONTWRITEBYTECODE", "1"),
        );
        if adapter.family() == "python" {
            spec.env
                .insert("PYTHONPATH".into(), "/environment/adapter".into());
        }
        spec.limits.timeout = deadline.saturating_duration_since(Instant::now());
        if let Some(settings) = super::foreign_settings(request)? {
            spec.env.extend(settings.environment);
        }
        let output = self
            .runner
            .run(&spec, Some(paths.clone()), &|| token.is_cancelled())
            .map_err(|error| map_sandbox_error(error, &request.handler))?;
        check_result(&output, &request.handler).map_err(|error| {
            if runinator_platform::errors::error_code_or_unknown(error.as_ref()) == "FUNC004" {
                super::reported_error(&runtime).unwrap_or(error)
            } else {
                error
            }
        })?;
        let result = paths.output(read_output_value(
            &runtime.join(OUTPUT_FILE),
            spec.limits.max_output_bytes,
        )?)?;
        Ok(InvocationOutcome {
            output: result,
            stdout: output.stdout,
            stderr: output.stderr,
            truncated: false,
            duration: started.elapsed(),
        })
    }
}

fn base_spec(request: &InvocationRequest, image: &str) -> Result<ContainerSpec, SendableError> {
    let mut limits = limits_for(request);
    limits.max_output_bytes = super::max_output_bytes(request)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let owner = fs::metadata(&request.package_path).map_err(unreadable)?;
        if owner.uid() == 0 {
            return Err(crate::errors::INVALID_REQUEST
                .error("container package execution requires an unprivileged worker account"));
        }
        limits.user = Some(format!("{}:{}", owner.uid(), owner.gid()));
    }
    Ok(ContainerSpec::new(image, "runinator-package")
        .with_working_dir(PACKAGE_DIR)
        .with_mount(Mount::read_only(&request.package_path, PACKAGE_DIR))
        .with_limits(limits))
}
fn expand(command: &[String], handler: &str) -> Vec<String> {
    command
        .iter()
        .map(|argument| {
            argument
                .replace("{package}", PACKAGE_DIR)
                .replace("{environment}", "/environment")
                .replace("{handler}", handler)
                .replace("{python_env}", "/environment/venv/bin/python")
                .replace("{python}", "python")
                .replace("{cargo}", "cargo")
                .replace("{exe_suffix}", "")
        })
        .collect()
}
fn check_result(
    output: &runinator_sandbox::ContainerOutput,
    handler: &str,
) -> Result<(), SendableError> {
    if output.stdout_truncated || output.stderr_truncated {
        return Err(INVALID_OUTPUT.error("container output exceeded its byte budget"));
    }
    if !output.succeeded() {
        return Err(INVOCATION_FAILED.error(format!(
            "'{handler}' exited with code {}: {}",
            output.exit_code,
            tail(&output.stderr)
        )));
    }
    Ok(())
}
fn unreadable(error: std::io::Error) -> SendableError {
    PACKAGE_UNREADABLE.error(error.to_string())
}

fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

fn save_image_info(
    environment: &std::path::Path,
    info: &serde_json::Value,
) -> Result<(), SendableError> {
    use std::io::Write;
    let bytes =
        serde_json::to_vec(info).map_err(|error| INVOCATION_FAILED.error(error.to_string()))?;
    let temporary = environment.join(".container-image.partial");
    let mut file = fs::File::create(&temporary).map_err(unreadable)?;
    file.write_all(&bytes)
        .and_then(|_| file.sync_all())
        .map_err(unreadable)?;
    fs::rename(temporary, environment.join(".container-image")).map_err(unreadable)?;
    #[cfg(unix)]
    fs::File::open(environment)
        .and_then(|directory| directory.sync_all())
        .map_err(unreadable)?;
    Ok(())
}
