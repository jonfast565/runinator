use super::*;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ReplicaStatus {
    Live,
    Stale,
    Offline,
}

impl ReplicaStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Live => "live",
            Self::Stale => "stale",
            Self::Offline => "offline",
        }
    }
}

impl TryFrom<&str> for ReplicaStatus {
    type Error = String;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        match value {
            "live" => Ok(Self::Live),
            "stale" => Ok(Self::Stale),
            "offline" => Ok(Self::Offline),
            other => Err(format!("Unknown replica status '{other}'")),
        }
    }
}
