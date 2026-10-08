use runinator_models::operating_profile::{
    OperatingProfile, ProfileTransition, RuntimePolicySnapshot,
};

/// the host's atomic view of profile, admissions, license, and transition progress.
pub trait ProfilePolicyPort: Send + Sync {
    fn snapshot(&self) -> RuntimePolicySnapshot;
    fn publish(
        &self,
        profile: OperatingProfile,
        paused: bool,
        transition: Option<ProfileTransition>,
    );
}
