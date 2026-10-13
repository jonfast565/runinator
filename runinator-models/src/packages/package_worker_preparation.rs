use super::PackagePreparationObservation;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// A preparation observation with its authenticated worker activation and freshness.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackageWorkerPreparation {
    pub replica_id: Uuid,
    pub runtime_id: String,
    pub worker_name: String,
    pub last_heartbeat_at: DateTime<Utc>,
    pub stale: bool,
    pub observation: PackagePreparationObservation,
}
