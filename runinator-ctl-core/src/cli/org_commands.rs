use super::*;

#[derive(Debug, Subcommand)]
pub enum OrgCommands {
    /// List the organizations you belong to, with your role in each.
    List,
    /// List every organization. Platform admin only.
    All,
    /// Select an organization for this and future commands. Available in the interactive repl too.
    Use { org: uuid::Uuid },
    /// Return to the platform authorization scope. Requires a platform role.
    Platform,
    /// Create an organization; you become its owner.
    Create { name: String },
    /// Rename an organization. Its slug and identifier remain unchanged.
    Rename { org: uuid::Uuid, name: String },
    /// Delete an organization.
    Delete { org: Uuid },
    /// Manage organization membership.
    Members {
        #[command(subcommand)]
        command: OrgMemberCommands,
    },
    /// Show an org's dedicated node allocation and projected monthly cost.
    Nodes { org: uuid::Uuid },
    /// Set an org's dedicated node count for a kind on a backend (quota-enforced).
    Scale {
        org: uuid::Uuid,
        /// Provisioning backend the nodes live on.
        #[arg(long, value_enum)]
        backend: CliProvisionBackend,
        /// Node kind to size.
        #[arg(long, value_enum)]
        kind: CliNodeKind,
        /// Exact number of nodes this org should hold.
        #[arg(long)]
        desired: u32,
    },
    /// Show an org's accrued usage and cost over the trailing 30 days.
    Usage { org: uuid::Uuid },
    /// Show an organization's quota and current allocation.
    Quota { org: Uuid },
}
