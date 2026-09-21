use super::*;

/// Durable state of one correlation-key generation. The store owns its atomic transitions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IngressAdmissionStatus {
    Active,
    Terminal,
}
