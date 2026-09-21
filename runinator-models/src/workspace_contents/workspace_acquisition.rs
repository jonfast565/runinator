use super::*;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum WorkspaceAcquisition {
    Acquired { checkout: WorkspaceCheckout },
    Busy,
    Conflict,
    Missing,
}
