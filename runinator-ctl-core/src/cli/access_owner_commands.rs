use super::*;

#[derive(Debug, Subcommand)]
pub enum AccessOwnerCommands {
    Show {
        resource_type: String,
        resource_id: Uuid,
    },
    Transfer {
        resource_type: String,
        resource_id: Uuid,
        scope_kind: String,
        #[arg(long)]
        scope_id: Option<Uuid>,
    },
}
