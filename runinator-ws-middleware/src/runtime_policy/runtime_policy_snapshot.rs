use runinator_models::{
    licensing::LicenseStatus,
    operating_profile::{OperatingProfile, ProfileTransition},
};

#[derive(Debug, Clone)]
pub struct RuntimePolicySnapshot {
    pub profile: OperatingProfile,
    pub license: LicenseStatus,
    pub admissions_paused: bool,
    pub transition: Option<ProfileTransition>,
}
