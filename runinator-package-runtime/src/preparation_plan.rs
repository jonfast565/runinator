use crate::{InvocationRequest, errors::INVALID_REQUEST};
use runinator_platform::errors::SendableError;
use std::{collections::BTreeMap, fs, path::Path};

/// one adapter's preparation and invocation recipe, independent of container mechanics.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct PreparationPlan {
    pub commands: Vec<Vec<String>>,
    pub command: Vec<String>,
    pub environment: BTreeMap<String, String>,
}

impl PreparationPlan {
    pub fn stage(
        request: &InvocationRequest,
        directory: &Path,
        execution_directory: &str,
        environment: &str,
        container: bool,
    ) -> Result<Self, SendableError> {
        request
            .runtime
            .validate()
            .map_err(|error| INVALID_REQUEST.error(error.to_string()))?;
        let adapter = crate::languages::adapter_for_request(request)?;
        let mut commands = Vec::new();
        if container {
            let version = crate::adapter_for(&request.runtime.runtime)
                .map(|(_, version)| version)
                .unwrap_or_default();
            let default_image = adapter.default_image(&version);
            if (request.runtime.image.is_none()
                || (request.runtime.prepare.is_empty()
                    && request.runtime.image.as_deref() == Some(default_image.as_str())))
                && let Some(runtime) =
                    runinator_models::foreign_language_runtime::ForeignLanguageRuntime::for_language(
                        adapter.family(),
                    )
            {
                commands.extend(runtime.prepare);
            }
            if adapter.family() == "python" {
                commands.push(vec![
                    "python".into(),
                    "-m".into(),
                    "venv".into(),
                    format!("{environment}/venv"),
                ]);
                if request.package_path.join("requirements.lock").is_file() {
                    commands.push(vec![
                        format!("{environment}/venv/bin/python"),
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
        }
        commands.extend(request.runtime.prepare.clone());
        if request.runtime.command.is_empty() || adapter.family() == "python" {
            fs::create_dir_all(directory)
                .map_err(|error| crate::errors::PACKAGE_UNREADABLE.error(error.to_string()))?;
            adapter.stage(
                &request.package_path,
                &request.handler,
                directory,
                execution_directory,
            )?;
            if request.runtime.command.is_empty() {
                let mut compilation = adapter.preparation(execution_directory, environment);
                for command in &mut compilation {
                    crate::runtime::apply_build_toolchain(request, command)?;
                }
                commands.extend(compilation);
            }
        }
        let command = if request.runtime.command.is_empty() {
            adapter.prepared_command(execution_directory, environment)
        } else {
            request.runtime.command.clone()
        };
        let mut plan = Self {
            commands,
            command,
            environment: BTreeMap::from([
                (
                    "RUNINATOR_PACKAGE".into(),
                    if container {
                        "/package".into()
                    } else {
                        request.package_path.to_string_lossy().into_owned()
                    },
                ),
                ("RUNINATOR_ENVIRONMENT".into(), environment.into()),
                ("PYTHONDONTWRITEBYTECODE".into(), "1".into()),
                ("CARGO_HOME".into(), format!("{environment}/cargo-cache")),
                ("GOCACHE".into(), format!("{environment}/go-cache")),
                ("GOMODCACHE".into(), format!("{environment}/go-mod-cache")),
                (
                    "DOTNET_CLI_HOME".into(),
                    format!("{environment}/dotnet-home"),
                ),
                (
                    "SWIFTPM_MODULECACHE_OVERRIDE".into(),
                    format!("{environment}/swift-modules"),
                ),
                (
                    "CLANG_MODULE_CACHE_PATH".into(),
                    format!("{environment}/clang-modules"),
                ),
            ]),
        };
        if container {
            for command in &mut plan.commands {
                *command = Self::expand_container(command, &request.handler);
            }
            plan.command = Self::expand_container(&plan.command, &request.handler);
            crate::runtime::apply_run_toolchain(request, &mut plan.command)?;
            if plan
                .command
                .first()
                .is_some_and(|executable| executable == "python")
            {
                plan.command[0] = format!("{environment}/venv/bin/python");
            }
        }
        if adapter.family() == "python" {
            plan.environment
                .insert("PYTHONPATH".into(), execution_directory.into());
        }
        Ok(plan)
    }

    pub fn container_image(request: &InvocationRequest) -> Result<String, SendableError> {
        let adapter = crate::languages::adapter_for_request(request)?;
        let version = crate::adapter_for(&request.runtime.runtime)
            .map(|(_, version)| version)
            .unwrap_or_default();
        let image = request
            .runtime
            .image
            .clone()
            .filter(|image| !image.trim().is_empty())
            .unwrap_or_else(|| crate::languages::image_for(adapter, &version));
        if image.is_empty() {
            return Err(
                INVALID_REQUEST.error("custom container runtimes require an explicit image")
            );
        }
        if image == "runinator-execution-tools" {
            return Ok(
                runinator_platform::env::non_empty("RUNINATOR_EXECUTION_TOOLS_IMAGE")
                    .unwrap_or_else(|| {
                        format!("runinator-execution-tools:{}", env!("CARGO_PKG_VERSION"))
                    }),
            );
        }
        Ok(image)
    }

    pub fn expand_container(command: &[String], handler: &str) -> Vec<String> {
        command
            .iter()
            .map(|argument| {
                argument
                    .replace("{package}", "/package")
                    .replace("{environment}", "/environment")
                    .replace("{handler}", handler)
                    .replace("{python_env}", "/environment/venv/bin/python")
                    .replace("{python}", "python")
                    .replace("{cargo}", "cargo")
                    .replace("{exe_suffix}", "")
            })
            .collect()
    }
}
