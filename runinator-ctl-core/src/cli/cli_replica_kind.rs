use super::*;

/// CLI-facing replica kind. wider than `CliNodeKind`, which only names the kinds a provisioner can
/// scale; every kind that registers can be listed.
#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum CliReplicaKind {
    Worker,
    Waker,
    Webservice,
    Background,
    Archiver,
    Postgres,
}

impl From<CliReplicaKind> for ReplicaKind {
    fn from(kind: CliReplicaKind) -> Self {
        match kind {
            CliReplicaKind::Worker => ReplicaKind::Worker,
            CliReplicaKind::Waker => ReplicaKind::Waker,
            CliReplicaKind::Webservice => ReplicaKind::Webservice,
            CliReplicaKind::Background => ReplicaKind::Background,
            CliReplicaKind::Archiver => ReplicaKind::Archiver,
            CliReplicaKind::Postgres => ReplicaKind::Postgres,
        }
    }
}
