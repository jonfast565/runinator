use super::*;

#[derive(Debug, Subcommand)]
pub enum ExecutionProfileCommands {
    /// List execution profiles in the active organization.
    List,
    /// Show one profile by UUID.
    Show { id: Uuid },
    /// Show desktop-agent approval, collection, and publication status for profiles.
    Status {
        /// Profile UUID. Omit to show every profile in the active organization.
        id: Option<Uuid>,
    },
    /// Add an execution profile from generic command-line fields and JSON specifications.
    Add {
        /// Stable profile name for workflow and adapter bindings.
        #[arg(long)]
        name: String,
        /// Optional description of the profile's credential material.
        #[arg(long)]
        description: Option<String>,
        /// Credential scope the profile can satisfy. Repeat for each scope.
        #[arg(long = "credential-scope", required = true)]
        credential_scopes: Vec<String>,
        /// ExecutionProfileCollectionSpec encoded as JSON.
        #[arg(long, value_name = "JSON")]
        collection: String,
        /// Optional ExecutionProfileExposureSpec encoded as JSON.
        #[arg(long, value_name = "JSON")]
        exposure: Option<String>,
        /// Preserve this UUID when reapplying the profile.
        #[arg(long)]
        id: Option<Uuid>,
    },
    /// Apply a JSON profile configuration, preserving the supplied or generated UUID.
    Apply {
        file: PathBuf,
        #[arg(long)]
        id: Option<Uuid>,
    },
    /// Delete a profile unless stored workflows reference it.
    Delete { id: Uuid },
    /// Request recollection and publication of a profile.
    Rotate { id: Uuid },
    /// Dry run collection without publishing a credential revision.
    Test { id: Uuid },
}
