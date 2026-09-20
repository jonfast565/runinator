#[allow(unused_imports)]
use super::*;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LicenseLimits {
    pub users: Option<u64>,
    pub organizations: Option<u64>,
    pub remote_agents: Option<u64>,
    pub replicas: Option<u64>,
}
