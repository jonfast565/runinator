//! product operating profiles and the capabilities they expose.

use std::{collections::BTreeSet, str::FromStr};

use serde::{Deserialize, Serialize};

use runinator_platform::validation::LONG_TEXT_MAX;
use runinator_platform::validation::SHORT_TEXT_MAX;
use runinator_platform::validation::Validate;
use runinator_platform::validation::ValidationError;
use runinator_platform::validation::optional_text;

pub const OPERATING_PROFILE_SCOPE: &str = "server";
pub const OPERATING_PROFILE_NAME: &str = "operating_profile";
pub const OPERATING_PROFILE_TRANSITION_NAME: &str = "operating_profile_transition";

mod runtime_capability;
pub use runtime_capability::RuntimeCapability;
mod runtime_topology;
pub use runtime_topology::RuntimeTopology;
mod access_mode;
pub use access_mode::AccessMode;
mod network_exposure;
pub use network_exposure::NetworkExposure;
mod capability_availability;
pub use capability_availability::CapabilityAvailability;
mod capability_state;
pub use capability_state::CapabilityState;

mod system_profile_response;
pub use system_profile_response::SystemProfileResponse;

mod profile_transition;
pub use profile_transition::ProfileTransition;
mod profile_transition_request;
pub use profile_transition_request::ProfileTransitionRequest;
mod profile_transition_state;
pub use profile_transition_state::ProfileTransitionState;
mod profile_transition_preflight;
pub use profile_transition_preflight::ProfileTransitionPreflight;
mod profile_transition_preflight_request;
pub use profile_transition_preflight_request::ProfileTransitionPreflightRequest;

mod operating_profile_state;
pub use operating_profile_state::OperatingProfileState;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum OperatingProfile {
    #[default]
    Personal,
    Team,
    Distributed,
}

impl OperatingProfile {
    pub const fn package_execution_policy(self) -> crate::packages::PackageExecutionPolicy {
        match self {
            Self::Personal | Self::Team => crate::packages::PackageExecutionPolicy::AllowHost,
            Self::Distributed => crate::packages::PackageExecutionPolicy::ContainerOnly,
        }
    }
    pub const ALL: [Self; 3] = [Self::Personal, Self::Team, Self::Distributed];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Personal => "personal",
            Self::Team => "team",
            Self::Distributed => "distributed",
        }
    }

    pub const fn authentication_required(self) -> bool {
        !matches!(self, Self::Personal)
    }

    pub const fn organization_context_required(self) -> bool {
        matches!(self, Self::Distributed)
    }

    pub fn capabilities(self) -> BTreeSet<RuntimeCapability> {
        use RuntimeCapability::*;

        match self {
            Self::Personal => BTreeSet::new(),
            Self::Team => [
                IdentityManagement,
                Organizations,
                ExecutionProfiles,
                RemoteAgents,
                ReplicaObservation,
                ReplicaScaling,
            ]
            .into_iter()
            .collect(),
            Self::Distributed => [
                IdentityManagement,
                Organizations,
                ExecutionProfiles,
                RemoteAgents,
                ReplicaObservation,
                ReplicaScaling,
                DistributedServices,
            ]
            .into_iter()
            .collect(),
        }
    }

    pub fn supports(self, capability: RuntimeCapability) -> bool {
        self.capabilities().contains(&capability)
    }

    pub const fn required_license_tier(self) -> Option<crate::licensing::LicenseTier> {
        match self {
            Self::Personal => None,
            Self::Team => Some(crate::licensing::LicenseTier::Team),
            Self::Distributed => Some(crate::licensing::LicenseTier::Enterprise),
        }
    }

    pub const fn topology(self) -> RuntimeTopology {
        match self {
            Self::Personal => RuntimeTopology::Embedded,
            Self::Team => RuntimeTopology::SingleNode,
            Self::Distributed => RuntimeTopology::Distributed,
        }
    }

    pub const fn access_mode(self) -> AccessMode {
        match self {
            Self::Personal => AccessMode::LocalOwner,
            Self::Team | Self::Distributed => AccessMode::AuthenticatedMultiUser,
        }
    }

    pub const fn network_exposure(self) -> NetworkExposure {
        match self {
            Self::Personal => NetworkExposure::LocalOnly,
            Self::Team | Self::Distributed => NetworkExposure::Networked,
        }
    }
}

impl std::fmt::Display for OperatingProfile {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl FromStr for OperatingProfile {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_ascii_lowercase().as_str() {
            "personal" => Ok(Self::Personal),
            "team" => Ok(Self::Team),
            "distributed" => Ok(Self::Distributed),
            _ => Err(format!(
                "unknown operating profile '{value}'; expected personal, team, or distributed"
            )),
        }
    }
}

#[cfg(test)]
#[path = "operating_profile_tests.rs"]
mod tests;

mod runtime_policy_snapshot;
pub use runtime_policy_snapshot::RuntimePolicySnapshot;
