use super::*;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case", tag = "kind", content = "member")]
pub enum RestartSelector {
    #[default]
    Entry,
    Current,
    Member(String),
}
