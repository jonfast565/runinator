use super::*;

/// the bump level applied when duplicating or versioning a workflow.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SemVerBump {
    Major,
    #[default]
    Minor,
    Patch,
}

impl SemVerBump {
    pub const fn as_str(self) -> &'static str {
        match self {
            SemVerBump::Major => "major",
            SemVerBump::Minor => "minor",
            SemVerBump::Patch => "patch",
        }
    }
}
