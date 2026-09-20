use std::sync::RwLock;

use runinator_models::{
    licensing::{LicenseState, LicenseStatus},
    operating_profile::{
        CapabilityAvailability, CapabilityState, OperatingProfile, ProfileTransition,
        RuntimeCapability, SystemProfileResponse,
    },
};

mod runtime_policy_snapshot;
pub use runtime_policy_snapshot::RuntimePolicySnapshot;

/// Live product-boundary state shared by middleware, handlers, and control surfaces.
pub struct RuntimePolicy {
    snapshot: RwLock<RuntimePolicySnapshot>,
}

#[cfg(test)]
#[path = "runtime_policy_tests.rs"]
mod tests;

impl RuntimePolicy {
    pub fn new(profile: OperatingProfile, license: LicenseStatus) -> Self {
        Self {
            snapshot: RwLock::new(RuntimePolicySnapshot {
                profile,
                license,
                admissions_paused: false,
                transition: None,
            }),
        }
    }

    pub fn snapshot(&self) -> RuntimePolicySnapshot {
        let mut snapshot = self
            .snapshot
            .read()
            .unwrap_or_else(|error| error.into_inner())
            .clone();
        snapshot.license.state = snapshot.license.effective_state(chrono::Utc::now());
        snapshot
    }

    pub fn profile(&self) -> OperatingProfile {
        self.snapshot().profile
    }

    pub fn authentication_required(&self) -> bool {
        self.profile().authentication_required()
    }

    pub fn supports(&self, capability: RuntimeCapability) -> bool {
        self.profile().supports(capability)
    }

    pub fn paid_mutations_allowed(&self) -> bool {
        matches!(
            self.snapshot().license.state,
            LicenseState::NotRequired | LicenseState::Valid | LicenseState::Grace
        )
    }

    pub fn set_profile(&self, profile: OperatingProfile) {
        self.write().profile = profile;
    }

    pub fn set_license(&self, license: LicenseStatus) {
        self.write().license = license;
    }

    pub fn set_admissions_paused(&self, paused: bool) {
        self.write().admissions_paused = paused;
    }

    pub fn set_transition(&self, transition: Option<ProfileTransition>) {
        self.write().transition = transition;
    }

    pub fn system_profile(&self) -> SystemProfileResponse {
        let snapshot = self.snapshot();
        SystemProfileResponse {
            profile: snapshot.profile,
            topology: snapshot.profile.topology(),
            access_mode: snapshot.profile.access_mode(),
            network_exposure: snapshot.profile.network_exposure(),
            capabilities: snapshot.profile.capabilities(),
            capability_availability: RuntimeCapability::ALL
                .into_iter()
                .map(|capability| {
                    if !snapshot.profile.supports(capability) {
                        return CapabilityAvailability::for_profile(snapshot.profile, capability);
                    }
                    if !matches!(
                        snapshot.license.state,
                        LicenseState::NotRequired | LicenseState::Valid | LicenseState::Grace
                    ) {
                        return CapabilityAvailability {
                            capability,
                            state: CapabilityState::LicenseRequired,
                            reason: Some("a valid license is required for changes".into()),
                        };
                    }
                    CapabilityAvailability {
                        capability,
                        state: CapabilityState::Enabled,
                        reason: None,
                    }
                })
                .collect(),
            license_state: snapshot.license.state,
            license_expires_at: snapshot.license.expires_at,
            license_grace_ends_at: snapshot.license.grace_ends_at,
            admissions_paused: snapshot.admissions_paused,
            transition: snapshot.transition,
        }
    }

    fn write(&self) -> std::sync::RwLockWriteGuard<'_, RuntimePolicySnapshot> {
        self.snapshot
            .write()
            .unwrap_or_else(|error| error.into_inner())
    }
}
