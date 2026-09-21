use super::*;

/// Backend-owned classification used by operator timelines and other event consumers.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkflowTimelineCategory {
    #[default]
    User,
    System,
}
