//! application services that coordinate durable work for transport adapters.
//!
//! Each service is bound to the smallest store role it needs. HTTP handlers translate requests and
//! responses around these services; they do not reach through to the repository facade directly.

mod adapter_operations;
mod automation_operations;
mod catalog_operations;
mod code_packages;
mod console_operations;
mod debug_operations;
mod diagnostics_operations;
mod execution_profile_operations;
mod ingress_operations;
pub(crate) mod interaction_operations;
mod notification_operations;
mod operating_profile_operations;
mod orchestration_operations;
mod pack_operations;
mod package_invocations;
mod package_preparations;
mod pipeline_ingress;
mod pipeline_operations;
mod replica_registry;
mod run_operations;
mod scheduling_operations;
mod setting_operations;
mod workflow_authoring;
mod workflow_files;
mod workspace_operations;

pub use adapter_operations::{AdapterOperations, AdapterRoutingError};
pub use automation_operations::AutomationOperations;
pub use catalog_operations::{
    CatalogOperations, provider_catalog_item, provider_metadata_from_item,
    provider_metadata_from_items,
};
pub use code_packages::CodePackages;
pub use console_operations::ConsoleOperations;
pub use debug_operations::DebugOperations;
pub use diagnostics_operations::DiagnosticsOperations;
pub use execution_profile_operations::ExecutionProfileOperations;
pub use ingress_operations::IngressOperations;
pub use interaction_operations::InteractionOperations;
pub use notification_operations::NotificationOperations;
pub use operating_profile_operations::OperatingProfileOperations;
pub use orchestration_operations::{
    IntentDecision, OrchestrationOperations, OutOfBandOverrideRequest, choose_intent,
};
pub use pack_operations::{PackImportRequest, PackOperations, PackReadinessRequest};
pub use package_invocations::PackageInvocations;
pub use package_preparations::PackagePreparations;
pub use pipeline_ingress::{PipelineIngressError, PipelineIngressRequest, PipelineIngressResult};
pub use pipeline_operations::PipelineOperations;
pub use replica_registry::{
    AgentMachineInvalidation, DEFAULT_REPLICA_DELETE_SECONDS, DEFAULT_REPLICA_REAP_SECONDS,
    REPLICA_SAMPLE_RETENTION_SECONDS, REPLICA_STALE_SECONDS, ReplicaRegistry,
};
pub use run_operations::{CreateWorkflowRunRequest, RunOperations};
pub use scheduling_operations::SchedulingOperations;
pub use setting_operations::{SettingConfiguration, SettingOperations};
pub use workflow_authoring::WorkflowAuthoring;
pub use workflow_files::WorkflowFiles;
pub use workspace_operations::{
    DEFAULT_WORKER_LOSS_GRACE_SECONDS, DEFAULT_WORKSPACE_LEASE_SECONDS, WorkspaceAllocationRequest,
    WorkspaceOperations, WorkspaceRecovery,
};

#[cfg(test)]
#[path = "adapter_operations_tests.rs"]
mod adapter_operations_tests;
#[cfg(test)]
#[path = "diagnostics_operations_tests.rs"]
mod diagnostics_operations_tests;
#[cfg(test)]
#[path = "interaction_operations_tests.rs"]
mod interaction_operations_tests;
#[cfg(test)]
#[path = "pack_operations_tests.rs"]
mod pack_operations_tests;
#[cfg(test)]
#[path = "pipeline_operations_tests.rs"]
mod pipeline_operations_tests;
#[cfg(test)]
#[path = "replica_registry_tests.rs"]
mod replica_registry_tests;
#[cfg(test)]
#[path = "run_operations_tests.rs"]
mod run_operations_tests;
#[cfg(test)]
#[path = "workflow_authoring_tests.rs"]
mod workflow_authoring_tests;

mod durable_workspaces;
#[cfg(test)]
mod durable_workspaces_tests;
mod workspace_content;
mod workspace_objects;
mod workspace_retention;
#[cfg(test)]
mod workspace_seal_benchmark;
mod workspace_seal_objects;
mod workspace_storage;
mod workspace_stream;
mod workspace_validation;
pub use durable_workspaces::{WorkspaceContent, WorkspaceService, run_workspace_storage_cleanup};

mod adapter_deliveries;
pub(crate) use adapter_deliveries::process_delivery;
pub use adapter_deliveries::redact_adapter_diagnostic;

mod workflow_ingress;
pub use workflow_ingress::{
    WorkflowIngressContext, WorkflowIngressStore, process_workflow_ingress,
};

mod workspace_transfers;

pub use workspace_transfers::run_workspace_transfers;

mod workspace_cursor;

#[cfg(test)]
mod workspace_directory_benchmark;

mod profile_transitions;
pub use profile_transitions::{
    ProfilePolicyPort, ProfileTransitionActions, ProfileTransitionCoordinator,
    ProfileTransitionError, ProfileTransitionOutcome,
};

mod schema_cancellation;
