//! application service for commands that create or change workflow runs.
//!
//! The HTTP surface supplies request parsing and authorization. This service owns the durable
//! command, its broker side effect, and the broker-backed UI notification so those three actions
//! cannot drift between transports.

use std::collections::BTreeSet;
use std::sync::Arc;

use runinator_broker_core::{Broker, EmbeddedEngineSignals, UiEventPublisher, emit_workflow_run};
use runinator_models::auth::ResourceType;
use runinator_models::files::FileScope;
use runinator_models::files::referenced_file_ids;
use runinator_models::interrupt::InterruptSource;
use runinator_models::replicas::WorkflowRunProvenance;
use runinator_models::runs::RunSearch;
use runinator_models::value::Value;
use runinator_models::web::TaskResponse;
use runinator_models::workflows::WorkflowRun;
use runinator_models::workflows::WorkflowStatus;
use runinator_platform::errors::SendableError;
use runinator_store::{
    EngineStore,
    roles::{
        AiUsageStore, FileStore, OrchestrationStore, RunStore, ScheduleStore, WorkflowVmStore,
    },
};
use uuid::Uuid;

use crate::repository;

mod run_operations;
pub use run_operations::RunOperations;

mod create_workflow_run_request;
pub use create_workflow_run_request::CreateWorkflowRunRequest;
