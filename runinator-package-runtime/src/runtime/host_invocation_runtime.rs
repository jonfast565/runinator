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
        request.require_host_execution()?;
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
        super::stage_invocation_payload(&runtime, request)?;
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
        let services = request
            .context
            .get("request")
            .map(|value| value.decode::<runinator_models::runs::ProviderExecutionRequest>())
            .transpose()
            .map_err(|error| crate::errors::INVALID_REQUEST.error(error.to_string()))?
            .map(|request| {
                Arc::new(crate::InvocationServices::new(
                    request,
                    logs.sink.clone(),
                    token.clone(),
                    deadline,
                ))
            });
        let invocation_logs = if let Some(services) = &services {
            Arc::new(ProcessLogs {
                sink: Some(services.clone()),
                tail: Mutex::new(VecDeque::new()),
                capture: Mutex::new(None),
                truncated: std::sync::atomic::AtomicBool::new(false),
            })
        } else {
            logs
        };
        let result = host_process::run(&mut command, invocation_logs, deadline, &token);
        if let Some(error) = services
            .as_ref()
            .and_then(|services| services.take_failure())
        {
            return Err(error);
        }
        result.map_err(|error| {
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
        request.require_host_execution()?;
        crate::preparation_observer::observe_resolution(request, token, deadline, || {
            let logs = Arc::new(ProcessLogs {
                sink: super::preparation_logs::diagnostic_sink(logs.sink.clone()),
                tail: Mutex::new(VecDeque::new()),
                capture: Mutex::new(None),
                truncated: std::sync::atomic::AtomicBool::new(false),
            });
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
                    let plan = crate::PreparationPlan::stage(
                        request,
                        &adapter_directory,
                        &adapter_directory.to_string_lossy(),
                        &environment.to_string_lossy(),
                        false,
                    )?;
                    let preparation = plan.commands;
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
