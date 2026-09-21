use super::*;

#[derive(Debug, Subcommand)]
pub enum ReplicaCommands {
    /// List registered replicas and their ids, optionally filtered by kind or status.
    List {
        /// Only replicas of one kind.
        #[arg(long, value_enum)]
        kind: Option<CliReplicaKind>,
        /// Only replicas in one status.
        #[arg(long, value_enum)]
        status: Option<CliReplicaStatus>,
        /// Only show replicas still reporting in.
        #[arg(long)]
        live: bool,
    },
    /// Show one replica by id, including the attributes it heartbeats.
    Show { replica_id: Uuid },
    /// Print just the replica ids, one per line, for piping into another command.
    Ids {
        /// Only replicas of one kind.
        #[arg(long, value_enum)]
        kind: Option<CliReplicaKind>,
        /// Only replicas in one status.
        #[arg(long, value_enum)]
        status: Option<CliReplicaStatus>,
    },
    /// List the providers one replica has registered.
    Providers { replica_id: Uuid },
    /// Show one replica's recent cpu/memory telemetry.
    Samples {
        replica_id: Uuid,
        /// Look-back window in seconds; defaults to the last hour.
        #[arg(long)]
        since_seconds: Option<i64>,
        /// Cap on the samples printed, newest last.
        #[arg(long, default_value_t = 20)]
        limit: usize,
    },
}
