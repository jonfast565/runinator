#[allow(unused_imports)]
use super::*;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileTransitionPreflight {
    pub source: OperatingProfile,
    pub target: OperatingProfile,
    pub ready: bool,
    pub active_runs: usize,
    pub users: usize,
    pub organizations: usize,
    pub execution_profiles: usize,
    pub remote_agents: usize,
    #[serde(default)]
    pub effects: Vec<String>,
    #[serde(default)]
    pub blockers: Vec<String>,
}
