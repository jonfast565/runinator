#[allow(unused_imports)]
use super::*;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileTransition {
    pub id: uuid::Uuid,
    pub source: OperatingProfile,
    pub target: OperatingProfile,
    pub state: ProfileTransitionState,
    pub started_at: chrono::DateTime<chrono::Utc>,
    pub blocker_count: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}
