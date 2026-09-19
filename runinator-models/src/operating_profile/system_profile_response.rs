#[allow(unused_imports)]
use super::*;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SystemProfileResponse {
    pub profile: OperatingProfile,
    pub capabilities: BTreeSet<RuntimeCapability>,
}

impl From<OperatingProfile> for SystemProfileResponse {
    fn from(profile: OperatingProfile) -> Self {
        Self {
            profile,
            capabilities: profile.capabilities(),
        }
    }
}
