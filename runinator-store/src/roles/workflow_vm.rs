//! Durable host contract for the compiled workflow VM.
//!
//! The important operation is [`WorkflowVmStore::suspend_on_effect`]: it updates the frozen
//! continuation, records its uniquely-identified effect and queues its external delivery in one
//! transaction. Implementations must make a duplicate `(continuation_id, sequence)` a no-op.

use std::future::Future;

use chrono::{DateTime, Utc};
use runinator_comm::{EffectCommand, EffectDispatchRecord};
use runinator_models::replicas::WorkflowRunProvenance;
use runinator_models::value::Value;
use runinator_models::workflow_vm::WorkflowContinuation;
use runinator_models::workflow_vm::WorkflowEffect;
use runinator_models::workflow_vm::WorkflowEffectOutputEvent;
use runinator_models::workflow_vm::WorkflowEffectStatus;
use runinator_models::workflow_vm::WorkflowInterruptOutcome;
use runinator_models::workflow_vm::WorkflowJournalEntry;
use runinator_models::workflow_vm::WorkflowJournalRecord;
use runinator_models::workflow_vm::WorkflowModule;
use runinator_models::workflow_vm::WorkflowPendingInterrupt;
use runinator_models::workflows::WorkflowDefinition;
use runinator_models::workflows::WorkflowRun;
use runinator_models::workflows::WorkflowStatus;
use runinator_platform::errors::SendableError;
use uuid::Uuid;

/// Persistence used only by the compiled workflow runtime and its durable host.

/// An effect completion and its optional portable workspace snapshot.
mod workflow_timer_interrupt;
pub use workflow_timer_interrupt::WorkflowTimerInterrupt;

mod new_workflow_vm_run;
pub use new_workflow_vm_run::NewWorkflowVmRun;

mod workflow_replay_seed;
pub use workflow_replay_seed::WorkflowReplaySeed;

mod workflow_vm_store;
pub use workflow_vm_store::WorkflowVmStore;

mod workspace_effect_settlement;
pub use workspace_effect_settlement::WorkspaceEffectSettlement;
