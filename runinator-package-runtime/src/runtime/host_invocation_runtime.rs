use super::{
    CONTEXT_FILE, INPUT_FILE, InvocationOutcome, InvocationRuntime, OUTPUT_FILE, host_process,
    host_toolchain::{HostToolchain, environment_python},
    prepared_package::PreparedPackage,
    process_logs::ProcessLogs,
    read_output_value, staging_dir,
};
use crate::InvocationRequest;
use runinator_platform::{cancellation_token::CancellationToken, errors::SendableError};
use runinator_sandbox::LineSink;
use std::{
    collections::VecDeque,
    process::Command,
    sync::{Arc, Mutex},
    time::Instant,
};

pub struct HostInvocationRuntime;

impl InvocationRuntime for HostInvocationRuntime {
    fn name(&self) -> &'static str {
        "host"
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
        let logs = Arc::new(ProcessLogs {
            sink: logs,
            tail: Mutex::new(VecDeque::new()),
            capture: Mutex::new(None),
            truncated: std::sync::atomic::AtomicBool::new(false),
        });
        let (prepared, toolchain) = self.prepare(request, logs.clone(), deadline, &token)?;
        let adapter = crate::languages::adapter_for_request(request)?;
        let runtime = staging_dir(&request.package_path)?;
        super::prepare_payload(&runtime, request)?;
        let mut argv = if request.runtime.command.is_empty() {
            adapter.prepared_command(
                &prepared.directory.join("adapter").to_string_lossy(),
                &prepared.directory.to_string_lossy(),
            )
        } else {
            toolchain.expand(
                &request.runtime.command,
                &request.package_path,
                &prepared.directory,
                &request.handler,
            )
        };
        toolchain.default_executable(&mut argv);
        super::apply_run_toolchain(request, &mut argv)?;
        if argv
            .first()
            .is_some_and(|executable| executable == "python")
        {
            argv[0] = environment_python(&prepared.directory)
                .to_string_lossy()
                .into_owned();
        }
        let mut command = Command::new(&argv[0]);
        command
            .args(&argv[1..])
            .current_dir(&request.package_path)
            .env("RUNINATOR_PACKAGE", &request.package_path)
            .env("RUNINATOR_HANDLER", &request.handler)
            .env("RUNINATOR_INPUT", runtime.join(INPUT_FILE))
            .env("RUNINATOR_CONTEXT", runtime.join(CONTEXT_FILE))
            .env("RUNINATOR_OUTPUT", runtime.join(OUTPUT_FILE))
            .env("RUNINATOR_ENVIRONMENT", &prepared.directory)
            .env("PYTHONDONTWRITEBYTECODE", "1");
        if toolchain.python.is_some() {
            command.env("PYTHONPATH", prepared.directory.join("adapter"));
        }
        if let Some(host) = request
            .context
            .get("request")
            .map(|value| value.decode::<runinator_models::runs::ProviderExecutionRequest>())
            .transpose()
            .map_err(|error| crate::errors::INVALID_REQUEST.error(error.to_string()))?
        {
            if let Some(profile) = host.execution_profile {
                if let Some(home) = profile.home {
                    command.env("HOME", home);
                }
                command.envs(profile.environment);
            }
            command.envs(host.credential_injections.environment);
        }
        if let Some(settings) = super::foreign_settings(request)? {
            command.envs(settings.environment);
        }
        host_process::run(&mut command, logs, deadline, &token).map_err(|error| {
            if runinator_platform::errors::error_code_or_unknown(error.as_ref()) == "FUNC004" {
                super::reported_error(&runtime).unwrap_or(error)
            } else {
                error
            }
        })?;
        Ok(InvocationOutcome {
            output: read_output_value(
                &runtime.join(OUTPUT_FILE),
                super::max_output_bytes(request)?,
            )?,
            stdout: String::new(),
            stderr: String::new(),
            truncated: false,
            duration: started.elapsed(),
        })
    }
}

impl HostInvocationRuntime {
    pub(super) fn prepare(
        &self,
        request: &InvocationRequest,
        logs: Arc<ProcessLogs>,
        deadline: Instant,
        token: &CancellationToken,
    ) -> Result<(PreparedPackage, HostToolchain), SendableError> {
        crate::preparation_observer::observe_resolution(request, token, deadline, || {
            let logs = Arc::new(ProcessLogs {
                sink: super::preparation_logs::diagnostic_sink(logs.sink.clone()),
                tail: Mutex::new(VecDeque::new()),
                capture: Mutex::new(None),
                truncated: std::sync::atomic::AtomicBool::new(false),
            });
            let adapter = crate::languages::adapter_for_request(request)?;
            let toolchain = HostToolchain::resolve(request, logs.clone(), deadline, token)?;
            let prepared = PreparedPackage::prepare_with(
                request,
                &toolchain.identity,
                deadline,
                token,
                |_| true,
                |environment| {
                    if let Some(python) = &toolchain.python {
                        let mut command = Command::new(python);
                        command.args(["-m", "venv"]).arg(environment.join("venv"));
                        toolchain.configure(&mut command);
                        host_process::run(&mut command, logs.clone(), deadline, token)?;
                        if request.package_path.join("requirements.lock").is_file() {
                            let mut command = Command::new(environment_python(environment));
                            command
                                .args([
                                    "-m",
                                    "pip",
                                    "install",
                                    "--require-hashes",
                                    "--no-input",
                                    "-r",
                                ])
                                .arg(request.package_path.join("requirements.lock"));
                            toolchain.configure(&mut command);
                            host_process::run(&mut command, logs.clone(), deadline, token)?;
                        }
                    }
                    let adapter_directory = environment.join("adapter");
                    let mut preparation = request.runtime.prepare.clone();
                    if request.runtime.command.is_empty() || toolchain.python.is_some() {
                        std::fs::create_dir_all(&adapter_directory).map_err(|error| {
                            crate::errors::PACKAGE_UNREADABLE.error(error.to_string())
                        })?;
                        adapter.stage(
                            &request.package_path,
                            &request.handler,
                            &adapter_directory,
                            &adapter_directory.to_string_lossy(),
                        )?;
                        let mut compilation = adapter.preparation(
                            &adapter_directory.to_string_lossy(),
                            &environment.to_string_lossy(),
                        );
                        for command in &mut compilation {
                            super::apply_build_toolchain(request, command)?;
                        }
                        if request.runtime.command.is_empty() {
                            preparation.extend(compilation);
                        }
                    }
                    for argv in preparation {
                        let mut argv = toolchain.expand(
                            &argv,
                            &request.package_path,
                            environment,
                            &request.handler,
                        );
                        toolchain.default_executable(&mut argv);
                        let mut command = Command::new(&argv[0]);
                        toolchain.configure(&mut command);
                        command
                            .args(&argv[1..])
                            .current_dir(if request.runtime.command.is_empty() {
                                &adapter_directory
                            } else {
                                &request.package_path
                            })
                            .env("RUNINATOR_PACKAGE", &request.package_path)
                            .env("RUNINATOR_ENVIRONMENT", environment);
                        command
                            .env("GOCACHE", environment.join("go-cache"))
                            .env("GOMODCACHE", environment.join("go-mod-cache"))
                            .env("DOTNET_CLI_HOME", environment.join("dotnet-home"))
                            .env(
                                "SWIFTPM_MODULECACHE_OVERRIDE",
                                environment.join("swift-modules"),
                            )
                            .env("CLANG_MODULE_CACHE_PATH", environment.join("clang-modules"));
                        if toolchain.rust.is_some() {
                            command.env("CARGO_HOME", environment.join("cargo-cache"));
                        }
                        host_process::run(&mut command, logs.clone(), deadline, token)?;
                    }
                    Ok(())
                },
            )?;
            Ok((prepared, toolchain))
        })
    }
}
