use runinator_models::value::Value;
use serde::Serialize;

#[derive(Serialize)]
pub(super) struct ApprovalResult {
    pub(super) approval_type: String,
    pub(super) prompt: String,
    pub(super) metadata: Value,
}
