use super::*;

#[derive(Debug, Subcommand)]
pub enum NodeCommands {
    /// List provisioning backends and current node group sizing.
    List,
    /// Add nodes of a kind on a backend, raising the desired count by --count.
    SpinUp {
        /// Provisioning backend to add nodes on.
        #[arg(long, value_enum)]
        backend: CliProvisionBackend,
        /// Node kind to add.
        #[arg(long, value_enum)]
        kind: CliNodeKind,
        /// How many nodes to add to the current desired count.
        #[arg(long, default_value_t = 1)]
        count: u32,
        /// Routing label as KEY=VALUE applied to spun-up nodes; repeat for multiple.
        #[arg(long = "label")]
        labels: Vec<String>,
    },
    /// Set the exact desired node count for a kind on a backend.
    Scale {
        /// Provisioning backend the node group lives on.
        #[arg(long, value_enum)]
        backend: CliProvisionBackend,
        /// Node kind to size.
        #[arg(long, value_enum)]
        kind: CliNodeKind,
        /// Exact number of nodes to run.
        #[arg(long)]
        desired: u32,
    },
    /// Stop and remove a single node instance by id.
    Stop {
        /// Provisioning backend the node runs on.
        #[arg(long, value_enum)]
        backend: CliProvisionBackend,
        /// Instance id, as listed by `nodes list`.
        #[arg(long)]
        node: String,
    },
}
