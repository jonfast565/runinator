use super::*;

/// One availability observation sent by a broker-only runtime to the engine.
///
/// `Available` is both registration and heartbeat: the runtime owns its identity before the
/// asynchronous message is applied, which lets a worker safely use that identity in broker targets
/// and effect claims. The engine is the single durable writer of the replica row. A clean shutdown
/// sends `Offline`; missed observations still fall through to the normal stale/reap policy.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum ReplicaAvailability {
    Available {
        registration: ReplicaRegistrationRequest,
        /// Provider declarations travel with availability so a broker-only worker does not need a
        /// separate web-service API call just to be discoverable.
        #[serde(default)]
        providers: Vec<ProviderMetadata>,
    },
    Offline {
        replica_id: Uuid,
        runtime_id: String,
    },
}
