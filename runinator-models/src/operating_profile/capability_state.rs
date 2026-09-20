#[allow(unused_imports)]
use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CapabilityState {
    Enabled,
    UnavailableInProfile,
    LicenseRequired,
    TemporarilyUnavailable,
}
