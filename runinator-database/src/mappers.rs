use chrono::{DateTime, Utc};
use runinator_comm::{AgentDirectiveKind, AgentDirectiveRecord, AgentDirectiveState};
use runinator_models::auth::AgentEnrollmentToken;
use runinator_models::auth::AgentEnrollmentTokenRecord;
use runinator_models::auth::ApiKey;
use runinator_models::auth::ApiKeyRecord;
use runinator_models::auth::AuthSession;
use runinator_models::auth::Grant;
use runinator_models::auth::LocalCredential;
use runinator_models::auth::Permission;
use runinator_models::auth::PrincipalKind;
use runinator_models::auth::PrincipalType;
use runinator_models::auth::ResourceType;
use runinator_models::auth::Team;
use runinator_models::auth::User;
use runinator_models::billing::OrgQuota;
use runinator_models::billing::OrgResourceGroup;
use runinator_models::billing::UsageSample;
use runinator_models::console::ConsoleBinding;
use runinator_models::console::ConsoleCell;
use runinator_models::console::ConsoleCellKind;
use runinator_models::console::ConsoleCellStatus;
use runinator_models::console::ConsoleFunction;
use runinator_models::console::ConsoleSession;
use runinator_models::execution_profiles::ExecutionProfile;
use runinator_models::execution_profiles::ExecutionProfileAgentStatus;
use runinator_models::execution_profiles::ExecutionProfileApprovalState;
use runinator_models::execution_profiles::ExecutionProfileCollectionSpec;
use runinator_models::execution_profiles::ExecutionProfileExposureSpec;
use runinator_models::execution_profiles::ExecutionProfileHealth;
use runinator_models::execution_profiles::ExecutionProfileOperation;
use runinator_models::execution_profiles::ExecutionProfileOperationKind;
use runinator_models::execution_profiles::ExecutionProfileOperationState;
use runinator_models::execution_profiles::ExecutionProfileRevision;
use runinator_models::files::FileDescriptor;
use runinator_models::files::FileScope;
use runinator_models::files::StoredFile;
use runinator_models::functions::FunctionAdapterWorkflow;
use runinator_models::functions::FunctionAlias;
use runinator_models::functions::FunctionArtifact;
use runinator_models::functions::FunctionCatalogEntry;
use runinator_models::functions::FunctionExport;
use runinator_models::functions::FunctionPackage;
use runinator_models::functions::FunctionRuntimeSpec;
use runinator_models::functions::FunctionVersion;
use runinator_models::ingress_control::BrokerIngressRecord;
use runinator_models::ingress_control::BrokerIngressSession;
use runinator_models::ingress_control::BrokerIngressSessionMode;
use runinator_models::ingress_control::BrokerMessageDirection;
use runinator_models::ingress_control::BrokerMessageRecord;
use runinator_models::ingress_control::ExternalIngressGate;
use runinator_models::ingress_control::ExternalIngressGateMode;
use runinator_models::ingress_control::ExternalIngressRecord;
use runinator_models::ingress_control::IngressControlState;
use runinator_models::notifications::Notification;
use runinator_models::notifications::NotificationChannel;
use runinator_models::notifications::NotificationDelivery;
use runinator_models::notifications::NotificationDeliveryStatus;
use runinator_models::notifications::NotificationEvent;
use runinator_models::notifications::NotificationInteraction;
use runinator_models::notifications::NotificationInteractionState;
use runinator_models::notifications::NotificationPolicy;
use runinator_models::notifications::NotificationSeverity;
use runinator_models::orchestration::IngressAdmission;
use runinator_models::orchestration::IngressAdmissionStatus;
use runinator_models::orchestration::IngressEventDisposition;
use runinator_models::orchestration::IngressInboxEntry;
use runinator_models::orchestration::IngressQueueState;
use runinator_models::orchestration::IngressTarget;
use runinator_models::orchestration::IngressTargetKind;
use runinator_models::orgs::OrgMembership;
use runinator_models::orgs::OrgRole;
use runinator_models::orgs::Organization;
use runinator_models::pipelines::Pipeline;
use runinator_models::pipelines::PipelineDefaults;
use runinator_models::pipelines::PipelineMemberAttempt;
use runinator_models::pipelines::PipelineMemberAttemptStatus;
use runinator_models::pipelines::PipelineRun;
use runinator_models::pipelines::PipelineTrigger;
use runinator_models::provisioning::ProvisionBackend;
use runinator_models::rbac::ScopeKind;
use runinator_models::rbac::ScopeRef;
use runinator_models::replicas::ReplicaKind;
use runinator_models::replicas::ReplicaProviderRegistration;
use runinator_models::replicas::ReplicaRecord;
use runinator_models::replicas::ReplicaStatus;
use runinator_models::replicas::TriggerActorType;
use runinator_models::replicas::TriggerSourceKind;
use runinator_models::revisions::PipelineRevision;
use runinator_models::revisions::RevisionSource;
use runinator_models::revisions::WorkflowRevision;
use runinator_models::schedules::FreezeWindow;
use runinator_models::settings::SettingKind;
use runinator_models::settings::SettingRecord;
use runinator_models::telemetry::ReplicaSample;
use runinator_models::types::RuninatorType;
use runinator_models::value::Value;
use runinator_models::workflows::WorkflowDefinition;
use runinator_models::workflows::WorkflowGraph;
use runinator_models::workflows::WorkflowRun;
use runinator_models::workflows::WorkflowStatus;
use runinator_models::workflows::WorkflowTrigger;
use runinator_models::workflows::WorkflowTriggerKind;
use runinator_platform::errors::SendableError;
use sqlx::{ColumnIndex, Decode, Row, Type};
use uuid::Uuid;

fn parse_json(raw: String) -> Value {
    serde_json::from_str(&raw).unwrap_or(Value::Null)
}

fn parse_type(raw: String) -> RuninatorType {
    let value = parse_json(raw);
    serde_json::from_value(value.into()).expect("database stores canonical Runinator types")
}

/// define a row mapper generic over any sqlx row, with the column-decode bounds every mapper needs.
///
/// the `$row` identifier is supplied by the caller so the body and the generated signature share a
/// hygiene context. every column this codebase reads decodes as one of `i64`, `String`, `bool`,
/// `Uuid` (surrogate keys), `Option<i64>`, `Option<String>`, or `Option<Uuid>`, indexed by name.
macro_rules! row_mapper {
    ($name:ident($row:ident) -> $ret:ty $body:block) => {
        pub fn $name<R>($row: &R) -> $ret
        where
            R: Row,
            for<'c> &'c str: ColumnIndex<R>,
            for<'d> i64: Decode<'d, R::Database> + Type<R::Database>,
            for<'d> String: Decode<'d, R::Database> + Type<R::Database>,
            for<'d> bool: Decode<'d, R::Database> + Type<R::Database>,
            for<'d> Uuid: Decode<'d, R::Database> + Type<R::Database>,
            for<'d> Option<i64>: Decode<'d, R::Database> + Type<R::Database>,
            for<'d> Option<String>: Decode<'d, R::Database> + Type<R::Database>,
            for<'d> Option<Uuid>: Decode<'d, R::Database> + Type<R::Database>,
            for<'d> Vec<u8>: Decode<'d, R::Database> + Type<R::Database>,
        $body
    };
}

macro_rules! fallible_row_mapper {
    ($name:ident($row:ident) -> $ret:ty $body:block) => {
        pub fn $name<R>($row: &R) -> Result<$ret, SendableError>
        where
            R: Row,
            for<'c> &'c str: ColumnIndex<R>,
            for<'d> i64: Decode<'d, R::Database> + Type<R::Database>,
            for<'d> String: Decode<'d, R::Database> + Type<R::Database>,
            for<'d> bool: Decode<'d, R::Database> + Type<R::Database>,
            for<'d> Uuid: Decode<'d, R::Database> + Type<R::Database>,
            for<'d> Option<i64>: Decode<'d, R::Database> + Type<R::Database>,
            for<'d> Option<String>: Decode<'d, R::Database> + Type<R::Database>,
            for<'d> Option<Uuid>: Decode<'d, R::Database> + Type<R::Database>,
            for<'d> Vec<u8>: Decode<'d, R::Database> + Type<R::Database>,
        $body
    };
}

mod core;
pub use core::*;
mod console;
pub use console::*;
mod execution_profiles;
mod files;
mod functions;
pub use execution_profiles::*;
pub use files::*;
pub use functions::*;
mod workflow_vm;
pub use workflow_vm::*;
mod identity;
pub use identity::*;
mod workflows;
pub use workflows::*;
mod automation;
pub use automation::*;
mod replicas;
pub use replicas::*;
mod notifications;
pub use notifications::*;
mod ingress;
pub use ingress::*;
mod workspaces;
pub use workspaces::*;
mod orchestrations;
pub use orchestrations::*;

#[cfg(test)]
#[path = "mappers_tests.rs"]
mod mappers_tests;
