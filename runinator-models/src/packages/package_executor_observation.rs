use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// bounded executor readiness, independent of any package's preparation receipt.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PackageExecutorObservation {
    pub backend: String,
    pub ready: bool,
    pub checked_at: DateTime<Utc>,
    pub error_code: Option<String>,
    pub reason: Option<String>,
}
