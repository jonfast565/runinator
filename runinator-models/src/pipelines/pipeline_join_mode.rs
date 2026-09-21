use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PipelineJoinMode {
    #[default]
    All,
    Any,
    FirstSuccess,
}
