use clap::Args;
use runinator_models::workspaces::WorkspaceLimits;
use runinator_platform::errors::SendableError;

/// shared workspace limits for embedded and standalone engine hosts.
#[derive(Debug, Clone, Args)]
pub struct WorkspaceLimitsArgs {
    /// Maximum logical workspace bytes, including named results and sparse holes.
    #[arg(long, env = "RUNINATOR_WORKSPACE_MAX_BYTES", default_value_t = WorkspaceLimits::default().max_bytes, value_parser = clap::value_parser!(u64).range(1..))]
    pub workspace_max_bytes: u64,
    /// Maximum directory entries, including aliases, excluding the root.
    #[arg(long, env = "RUNINATOR_WORKSPACE_MAX_ENTRIES", default_value_t = WorkspaceLimits::default().max_entries, value_parser = clap::value_parser!(u64).range(1..))]
    pub workspace_max_entries: u64,
    /// Maximum canonical JSON bytes in named results.
    #[arg(long, env = "RUNINATOR_WORKSPACE_MAX_RESULTS_BYTES", default_value_t = WorkspaceLimits::default().max_results_bytes, value_parser = clap::value_parser!(u64).range(1..))]
    pub workspace_max_results_bytes: u64,
}

impl WorkspaceLimitsArgs {
    pub fn limits(&self) -> Result<WorkspaceLimits, SendableError> {
        WorkspaceLimits {
            max_bytes: self.workspace_max_bytes,
            max_entries: self.workspace_max_entries,
            max_results_bytes: self.workspace_max_results_bytes,
        }
        .validate()
    }
}

#[cfg(test)]
#[path = "workspace_limits_args_tests.rs"]
mod tests;
