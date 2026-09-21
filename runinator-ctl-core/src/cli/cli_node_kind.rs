use super::*;

/// CLI-facing node kind, mapped to the shared `ReplicaKind`.
#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum CliNodeKind {
    Worker,
    Waker,
    Webservice,
    Postgres,
}

impl From<CliNodeKind> for ReplicaKind {
    fn from(kind: CliNodeKind) -> Self {
        match kind {
            CliNodeKind::Worker => ReplicaKind::Worker,
            CliNodeKind::Waker => ReplicaKind::Waker,
            CliNodeKind::Webservice => ReplicaKind::Webservice,
            CliNodeKind::Postgres => ReplicaKind::Postgres,
        }
    }
}
