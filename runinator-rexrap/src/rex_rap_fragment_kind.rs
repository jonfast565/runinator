use super::*;

/// the supported standalone REXRAP fragment surfaces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RexRapFragmentKind {
    Expression,
    Condition,
    Do,
}
