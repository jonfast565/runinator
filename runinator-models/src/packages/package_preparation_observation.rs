use super::{PackageBinding, PackagePreparationState};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Bounded, credential-free preparation telemetry, independent of invocation outcomes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PackagePreparationObservation {
    pub binding: PackageBinding,
    pub cache_identity: String,
    pub state: PackagePreparationState,
    pub started_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub duration_millis: u64,
    pub cache_hit: bool,
    pub error_code: Option<String>,
    #[serde(default)]
    pub error_summary: Option<String>,
}
