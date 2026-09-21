use super::*;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum ReplicaKind {
    Worker,
    Waker,
    Webservice,
    Background,
    Postgres,
    Archiver,
}

impl ReplicaKind {
    /// every replica kind, in canonical node-pools display order. this is the single source of
    /// truth for enumerating kinds: adding a variant here surfaces it everywhere that iterates
    /// kinds (provisioner config, supported-kinds, and the node-pools UI) without further edits.
    pub const ALL: &'static [ReplicaKind] = &[
        Self::Webservice,
        Self::Worker,
        Self::Waker,
        Self::Background,
        Self::Archiver,
        Self::Postgres,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Worker => "worker",
            Self::Waker => "waker",
            Self::Webservice => "webservice",
            Self::Background => "background",
            Self::Postgres => "postgres",
            Self::Archiver => "archiver",
        }
    }

    /// control-plane kinds back the API or database; scaling one to zero would take the stack down,
    /// so the node-pools UI keeps a floor of one replica for them.
    pub fn is_control_plane(self) -> bool {
        matches!(self, Self::Webservice | Self::Postgres)
    }

    /// the smallest desired count the node-pools UI should allow scaling this kind to.
    pub fn min_desired(self) -> u32 {
        if self.is_control_plane() { 1 } else { 0 }
    }
}

impl TryFrom<&str> for ReplicaKind {
    type Error = String;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        match value {
            "worker" => Ok(Self::Worker),
            "waker" => Ok(Self::Waker),
            "webservice" => Ok(Self::Webservice),
            "background" => Ok(Self::Background),
            "postgres" => Ok(Self::Postgres),
            "archiver" => Ok(Self::Archiver),
            other => Err(format!("Unknown replica kind '{other}'")),
        }
    }
}
