use super::*;

#[derive(Debug, Subcommand)]
pub enum BrokerIngressCommands {
    /// List broker ingress inbox records.
    List {
        #[arg(long)]
        state: Option<String>,
        #[arg(long)]
        channel: Option<String>,
        #[arg(long, default_value_t = 200)]
        limit: i64,
    },
    /// Show the broker ingress session for a scope.
    Session {
        scope_kind: String,
        #[arg(long)]
        scope_id: Option<Uuid>,
    },
    /// Configure a broker ingress session.
    Configure {
        scope_kind: String,
        mode: String,
        #[arg(long)]
        scope_id: Option<Uuid>,
    },
    /// Renew a broker ingress session lease.
    Renew {
        scope_kind: String,
        #[arg(long)]
        scope_id: Option<Uuid>,
    },
    /// Approve one held broker inbox record.
    Approve { id: Uuid },
    /// Drop one held broker inbox record.
    Drop { id: Uuid },
}
