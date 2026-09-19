#[allow(unused_imports)]
use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuntimeCapability {
    IdentityManagement,
    Organizations,
    ExecutionProfiles,
    RemoteAgents,
    ReplicaObservation,
    ReplicaScaling,
    DistributedServices,
}

impl RuntimeCapability {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::IdentityManagement => "identity_management",
            Self::Organizations => "organizations",
            Self::ExecutionProfiles => "execution_profiles",
            Self::RemoteAgents => "remote_agents",
            Self::ReplicaObservation => "replica_observation",
            Self::ReplicaScaling => "replica_scaling",
            Self::DistributedServices => "distributed_services",
        }
    }
}
