use super::*;

#[derive(Debug, Subcommand)]
pub enum AdminTeamCommands {
    List,
    Create { name: String },
    Update { id: Uuid, name: String },
    Delete { id: Uuid },
    Members { id: Uuid },
    AddMember { id: Uuid, user: Uuid, role: String },
    RemoveMember { id: Uuid, user: Uuid },
}
