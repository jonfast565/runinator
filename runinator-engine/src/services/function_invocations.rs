//! application service for invoking packaged-function adapter workflows.

use std::sync::Arc;

use runinator_broker_core::{Broker, EmbeddedEngineSignals, UiEventPublisher, emit_workflow_run};
use runinator_models::functions::FunctionExport;
use runinator_models::functions::FunctionPackage;
use runinator_models::functions::FunctionVersion;
use runinator_models::functions::FunctionVersionRef;
use runinator_models::replicas::WorkflowRunProvenance;
use runinator_models::value::Value;
use runinator_models::workflows::WorkflowRun;
use runinator_platform::errors::SendableError;
use runinator_store::{
    EngineStore,
    roles::{DefinitionStore, DeliveryStore, FunctionStore, WorkflowVmStore},
};
use uuid::Uuid;

use crate::repository;

/// A resolved packaged-function export and the immutable adapter workflow that executes it.
mod resolved_function_invocation;
pub use resolved_function_invocation::ResolvedFunctionInvocation;

mod function_invocations;
pub use function_invocations::FunctionInvocations;
