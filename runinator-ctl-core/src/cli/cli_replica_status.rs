use super::*;

/// CLI-facing replica status.
#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum CliReplicaStatus {
    Live,
    Stale,
    Offline,
}

impl From<CliReplicaStatus> for ReplicaStatus {
    fn from(status: CliReplicaStatus) -> Self {
        match status {
            CliReplicaStatus::Live => ReplicaStatus::Live,
            CliReplicaStatus::Stale => ReplicaStatus::Stale,
            CliReplicaStatus::Offline => ReplicaStatus::Offline,
        }
    }
}
