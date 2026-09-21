use super::*;

#[derive(Subcommand)]
pub(super) enum Command {
    /// Build the cargo workspace and the host-only credential tools.
    Build(BuildArgs),
    /// Local (non-Kubernetes) dev stack.
    Local {
        #[command(subcommand)]
        command: LocalCommand,
    },
    /// Kubernetes build + deploy.
    K8s {
        /// seconds to wait for another xtask Kubernetes mutation to release the cluster lease.
        #[arg(long, global = true, default_value_t = 900)]
        deploy_lock_timeout_secs: u64,
        #[command(subcommand)]
        command: K8sCommand,
    },
}
