use super::*;

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ExecutionProfileSupport {
    #[default]
    Unsupported,
    Subprocess,
    InProcess,
}
