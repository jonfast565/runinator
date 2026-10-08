//! when work fires: workflow and pipeline triggers, firing claims, freeze windows, and backfill.
//!
//! one of the role traits `DatabaseImpl` composes. bound on this directly when a caller only
//! needs this slice of the store.

use std::{collections::HashMap, future::Future};

use chrono::{DateTime, Utc};
use uuid::Uuid;

use runinator_models::pipelines::PipelineRun;
use runinator_models::pipelines::PipelineTrigger;
use runinator_models::schedules::BackfillRequest;
use runinator_models::schedules::BackfillResponse;
use runinator_models::schedules::CalendarSubscription;
use runinator_models::schedules::FreezeWindow;
use runinator_models::schedules::NewCalendarSubscriptionRecord;
use runinator_models::schedules::NewFreezeWindow;
use runinator_models::schedules::TriggerFiringBatch;
use runinator_models::schedules::TriggerFiringRecord;
use runinator_models::value::Value;
use runinator_models::workflow_vm::WorkflowModule;
use runinator_models::workflows::WorkflowDefinition;
use runinator_models::workflows::WorkflowRun;
use runinator_models::workflows::WorkflowTrigger;
use runinator_platform::errors::SendableError;

/// Core persistence operations for Runinator.
/// When work fires: workflow and pipeline triggers, firing claims, freeze windows, and backfill.
mod scheduled_workflow_vm;
pub use scheduled_workflow_vm::ScheduledWorkflowVm;

mod schedule_store;
pub use schedule_store::ScheduleStore;
