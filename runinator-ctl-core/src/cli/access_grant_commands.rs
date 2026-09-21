use super::*;

#[derive(Debug, Subcommand)]
pub enum AccessGrantCommands {
    List {
        resource_type: String,
        resource_id: Uuid,
    },
    Grant {
        resource_type: String,
        resource_id: Uuid,
        principal_type: String,
        principal_id: Uuid,
        permission: String,
    },
    Revoke {
        resource_type: String,
        resource_id: Uuid,
        grant_id: Uuid,
    },
}
