#[allow(unused_imports)]
use super::*;

#[derive(Debug, Deserialize)]
pub struct WorkflowRunStatusRequest {
    pub status: WorkflowStatus,
    #[serde(default)]
    pub message: Option<String>,
}

impl Validate for WorkflowRunStatusRequest {
    fn validate(&self) -> Result<(), ValidationError> {
        optional_text("message", self.message.as_deref(), LONG_TEXT_MAX)
    }
}
