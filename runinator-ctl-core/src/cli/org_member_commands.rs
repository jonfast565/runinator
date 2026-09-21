use super::*;

#[derive(Debug, Subcommand)]
pub enum OrgMemberCommands {
    List { org: Uuid },
    Add { org: Uuid, user: Uuid, role: String },
    Update { org: Uuid, user: Uuid, role: String },
    Remove { org: Uuid, user: Uuid },
}
