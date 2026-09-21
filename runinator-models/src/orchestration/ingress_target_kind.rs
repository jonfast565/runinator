use super::*;

/// The artifact kind currently owning a correlation-key admission.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IngressTargetKind {
    Workflow,
    Pipeline,
}
