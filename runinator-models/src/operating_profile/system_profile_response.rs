#[allow(unused_imports)]
use super::*;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SystemProfileResponse {
    pub profile: OperatingProfile,
    pub capabilities: BTreeSet<RuntimeCapability>,
    #[serde(default)]
    pub license_state: crate::licensing::LicenseState,
    #[serde(default)]
    pub admissions_paused: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transition: Option<ProfileTransition>,
}

impl From<OperatingProfile> for SystemProfileResponse {
    fn from(profile: OperatingProfile) -> Self {
        Self {
            profile,
            capabilities: profile.capabilities(),
            license_state: if profile == OperatingProfile::Personal {
                crate::licensing::LicenseState::NotRequired
            } else {
                crate::licensing::LicenseState::Missing
            },
            admissions_paused: false,
            transition: None,
        }
    }
}
