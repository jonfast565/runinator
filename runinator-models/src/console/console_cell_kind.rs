use super::*;

/// what the classifier decided a cell was.
///
/// persisted rather than re-derived so a reader can see why a cell did or did not start a run
/// without re-classifying its source — which, for an edited cell, would answer about the new text
/// rather than the run that is on screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConsoleCellKind {
    Expression,
    Do,
    /// A function-only cell that updates the session library without binding a value.
    Library,
    Workflow,
}

impl ConsoleCellKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Expression => "expression",
            Self::Do => "do",
            Self::Library => "library",
            Self::Workflow => "workflow",
        }
    }
}

impl TryFrom<&str> for ConsoleCellKind {
    type Error = String;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        match value {
            "expression" => Ok(Self::Expression),
            "do" => Ok(Self::Do),
            "library" => Ok(Self::Library),
            "workflow" => Ok(Self::Workflow),
            other => Err(format!("Unknown console cell kind '{other}'")),
        }
    }
}
