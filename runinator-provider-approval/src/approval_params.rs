use runinator_models::value::Map;
use serde::Deserialize;

pub(super) const DEFAULT_APPROVAL_TYPE: &str = "generic";
pub(super) const DEFAULT_PROMPT: &str = "Approval required";

#[derive(Deserialize)]
pub(super) struct ApprovalParams {
    pub(super) approval_type: Option<String>,
    pub(super) prompt: Option<String>,
    #[serde(flatten)]
    pub(super) metadata: Map,
}
