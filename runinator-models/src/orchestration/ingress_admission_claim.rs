use super::*;

/// Result of atomically creating the active admission for one `(org, scope, correlation key)`.
/// The caller that receives `Acquired` is the only one permitted to start a new target run.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "outcome", content = "admission", rename_all = "snake_case")]
pub enum IngressAdmissionClaim {
    Acquired(IngressAdmission),
    Existing(IngressAdmission),
}
