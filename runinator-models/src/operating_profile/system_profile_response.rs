#[allow(unused_imports)]
use super::*;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SystemProfileResponse {
    #[serde(default)]
    pub execution_policy: crate::packages::PackageExecutionPolicy,
    pub profile: OperatingProfile,
    #[serde(default)]
    pub topology: RuntimeTopology,
    #[serde(default)]
    pub access_mode: AccessMode,
    #[serde(default)]
    pub network_exposure: NetworkExposure,
    pub capabilities: BTreeSet<RuntimeCapability>,
    #[serde(default)]
    pub capability_availability: Vec<CapabilityAvailability>,
    #[serde(default)]
    pub license_state: crate::licensing::LicenseState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub license_expires_at: Option<chrono::DateTime<chrono::Utc>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub license_grace_ends_at: Option<chrono::DateTime<chrono::Utc>>,
    #[serde(default)]
    pub admissions_paused: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transition: Option<ProfileTransition>,
}

impl From<OperatingProfile> for SystemProfileResponse {
    fn from(profile: OperatingProfile) -> Self {
        Self {
            execution_policy: profile.package_execution_policy(),
            profile,
            topology: profile.topology(),
            access_mode: profile.access_mode(),
            network_exposure: profile.network_exposure(),
            capabilities: profile.capabilities(),
            capability_availability: RuntimeCapability::ALL
                .into_iter()
                .map(|capability| CapabilityAvailability::for_profile(profile, capability))
                .collect(),
            license_state: if profile == OperatingProfile::Personal {
                crate::licensing::LicenseState::NotRequired
            } else {
                crate::licensing::LicenseState::Missing
            },
            license_expires_at: None,
            license_grace_ends_at: None,
            admissions_paused: false,
            transition: None,
        }
    }
}
