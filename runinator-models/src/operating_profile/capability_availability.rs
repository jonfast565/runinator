#[allow(unused_imports)]
use super::*;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapabilityAvailability {
    pub capability: RuntimeCapability,
    pub state: CapabilityState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

impl CapabilityAvailability {
    pub fn for_profile(profile: OperatingProfile, capability: RuntimeCapability) -> Self {
        if profile.supports(capability) {
            return Self {
                capability,
                state: CapabilityState::Enabled,
                reason: None,
            };
        }
        Self {
            capability,
            state: CapabilityState::UnavailableInProfile,
            reason: Some(format!(
                "{} is not available in {profile}",
                capability.as_str()
            )),
        }
    }
}
