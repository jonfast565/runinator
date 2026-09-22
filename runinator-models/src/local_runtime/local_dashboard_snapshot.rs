#[allow(unused_imports)]
use super::*;

/// Versioned, atomically-written local runtime attachment data.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalDashboardSnapshot {
    pub version: u32,
    pub host_id: String,
    pub host_kind: LocalRuntimeHostKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_profile: Option<crate::operating_profile::OperatingProfile>,
    pub pid: u32,
    pub started_at: String,
    pub updated_at: String,
    #[serde(default)]
    pub resource_samples: Vec<LocalResourceSample>,
    pub components: Vec<LocalRuntimeComponentSnapshot>,
    pub log_location: String,
}
