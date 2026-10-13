//! starts the local dev stack as a modular monolith by default, with the process supervisor kept
//! as an explicit compatibility topology.

use std::path::Path;

use anyhow::{Result, bail};

use crate::exec;
use crate::platform::executable_name;

pub struct LocalStackOptions<'a> {
    pub topology: LocalTopology,
    pub database_backend: &'a str,
    pub database_path: &'a Path,
    pub database_url: Option<&'a str>,
}

mod local_topology;
pub use self::local_topology::LocalTopology;

/// starts the selected local topology in the foreground.
pub fn start_local_stack(
    workspace_root: &Path,
    target_dir: &Path,
    options: &LocalStackOptions,
) -> Result<()> {
    let binary_name = match options.topology {
        LocalTopology::Standalone => "runinator-standalone",
        LocalTopology::Supervisor => "runinator-supervisor",
    };
    let binary = target_dir.join(executable_name(binary_name));
    if !binary.exists() {
        bail!(
            "{binary_name} binary was not found at {}. Build the workspace first.",
            binary.display()
        );
    }

    let mut envs: Vec<(&str, String)> =
        vec![("RUNINATOR_DATABASE", options.database_backend.to_string())];
    if options.database_backend == "sqlite" {
        envs.push((
            "RUNINATOR_SQLITE_PATH",
            options.database_path.display().to_string(),
        ));
    } else {
        let database_url = options
            .database_url
            .filter(|url| !url.is_empty())
            .ok_or_else(|| {
                anyhow::anyhow!("--database-url is required when --database is not sqlite")
            })?;
        envs.push(("RUNINATOR_DATABASE_URL", database_url.to_string()));
    }

    let binary_str = binary.display().to_string();
    let env_refs: Vec<(&str, &str)> = envs
        .iter()
        .map(|(key, value)| (*key, value.as_str()))
        .collect();
    match options.topology {
        LocalTopology::Standalone => {
            println!("Starting local Runinator stack via runinator-standalone");
            exec::run_with_env(
                &binary_str,
                &["start", "--foreground"],
                workspace_root,
                &env_refs,
            )
        }
        LocalTopology::Supervisor => {
            let config_path = workspace_root.join("runinator-supervisor.json");
            if !config_path.exists() {
                bail!("supervisor config not found at {}.", config_path.display());
            }
            let config_path_str = config_path.display().to_string();
            println!("Starting local Runinator stack via supervisor config '{config_path_str}'");
            exec::run_with_env(
                &binary_str,
                &["--config", &config_path_str, "start", "--foreground"],
                workspace_root,
                &env_refs,
            )
        }
    }
}
