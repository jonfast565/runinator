use super::*;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TriggerActorType {
    User,
    Replica,
    System,
}

impl TriggerActorType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::Replica => "replica",
            Self::System => "system",
        }
    }
}

impl TryFrom<&str> for TriggerActorType {
    type Error = String;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        match value {
            "user" => Ok(Self::User),
            "replica" => Ok(Self::Replica),
            "system" => Ok(Self::System),
            other => Err(format!("Unknown trigger actor type '{other}'")),
        }
    }
}
