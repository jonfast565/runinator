//! application service for invoking packaged-function adapter workflows.

use std::sync::Arc;

use runinator_broker_core::{Broker, EmbeddedEngineSignals, UiEventPublisher, emit_workflow_run};
use runinator_models::packages::CodePackage;
use runinator_models::packages::PackageExport;
use runinator_models::packages::PackageVersion;
use runinator_models::packages::PackageVersionRef;
use runinator_models::replicas::WorkflowRunProvenance;
use runinator_models::value::Value;
use runinator_models::workflows::WorkflowRun;
use runinator_platform::errors::SendableError;
use runinator_store::{
    EngineStore,
    roles::{DefinitionStore, DeliveryStore, PackageStore, WorkflowVmStore},
};
use uuid::Uuid;

use crate::repository;

/// A resolved packaged-function export and the immutable adapter workflow that executes it.
mod resolved_package_invocation;
pub use resolved_package_invocation::ResolvedPackageInvocation;

mod package_invocations;
pub use package_invocations::PackageInvocations;
