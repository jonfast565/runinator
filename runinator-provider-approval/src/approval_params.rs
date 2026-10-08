use runinator_models::value::Map;
use serde::Deserialize;

#[derive(Deserialize)]
pub(super) struct ApprovalParams {
    pub(super) approval_type: Option<String>,
    pub(super) prompt: Option<String>,
    #[serde(flatten)]
    pub(super) metadata: Map,
}

#[allow(unused_imports)]
pub(crate) use runinator_provider_metadata::approval::{DEFAULT_APPROVAL_TYPE, DEFAULT_PROMPT};
