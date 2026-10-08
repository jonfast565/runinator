use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use runinator_platform::validation::SHORT_TEXT_MAX;
use runinator_platform::validation::Validate;
use runinator_platform::validation::ValidationError;
use runinator_platform::validation::identifier;
use runinator_platform::validation::optional_text;
use runinator_platform::validation::required_text;

use crate::{providers::ProviderMetadata, value::Value};

/// routing labels the desktop agent forces on every replica it registers. they identify the
/// runtime rather than describing operator-chosen routing, and the agent refuses to let
/// configuration override them, so an enrolling party cannot choose them either. an enrollment
/// token therefore constrains the labels around these, never these themselves.
pub const DESKTOP_IDENTITY_LABELS: &[(&str, &str)] = &[("pool", "desktop"), ("runner", "desktop")];

/// whether `key`/`value` is one of the immutable desktop identity labels.
pub fn is_desktop_identity_label(key: &str, value: &str) -> bool {
    DESKTOP_IDENTITY_LABELS
        .iter()
        .any(|(label, expected)| *label == key && *expected == value)
}

mod replica_kind;
pub use self::replica_kind::ReplicaKind;

mod replica_status;
pub use self::replica_status::ReplicaStatus;

mod agent_connection_state;
pub use self::agent_connection_state::AgentConnectionState;

mod trigger_source_kind;
pub use self::trigger_source_kind::TriggerSourceKind;

mod trigger_actor_type;
pub use self::trigger_actor_type::TriggerActorType;

mod agent_status_report;
pub use agent_status_report::AgentStatusReport;

mod replica_registration_request;
pub use replica_registration_request::ReplicaRegistrationRequest;

mod replica_heartbeat_request;
pub use replica_heartbeat_request::ReplicaHeartbeatRequest;

mod replica_offline_request;
pub use replica_offline_request::ReplicaOfflineRequest;

mod replica_provider_registration_request;
pub use replica_provider_registration_request::ReplicaProviderRegistrationRequest;

mod replica_record;
pub use replica_record::ReplicaRecord;

mod replica_provider_registration;
pub use replica_provider_registration::ReplicaProviderRegistration;

mod replica_counts;
pub use replica_counts::ReplicaCounts;

mod replica_list_response;
pub use replica_list_response::ReplicaListResponse;

mod workflow_run_provenance;
pub use workflow_run_provenance::WorkflowRunProvenance;
