use super::*;

#[derive(Debug, Subcommand)]
pub enum AuditCommands {
    /// List audit records.
    List {
        #[arg(long)]
        actor: Option<Uuid>,
        #[arg(long)]
        action: Option<String>,
        #[arg(long, default_value_t = 200)]
        limit: i64,
    },
}
