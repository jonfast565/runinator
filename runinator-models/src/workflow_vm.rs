//! Versioned, durable execution vocabulary for the workflow virtual machine.
//!
//! A workflow definition remains the authoring representation.  A run executes a compiled
//! [`WorkflowModule`], and every externally-observable operation is represented by one
//! [`WorkflowEffect`].  These types deliberately contain no store or broker details: the runtime
//! decides which transition comes next while its host durably records and delivers effects.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::functions::FunctionBinding;
use crate::interrupt::{InterruptMode, InterruptSource};
use crate::invocation::InvocationModule;
use crate::orchestration::GateKind;
use crate::workflows::{WorkflowCondition, WorkflowNodeKind, WorkflowRetry};
use crate::workspaces::WORKSPACE_TIMELINE_STREAM;
use crate::{value::Value, workflows::WorkflowStatus};

/// The workflow bytecode version understood by this runtime.
pub const WORKFLOW_VM_VERSION: u32 = 1;
/// The serialized continuation version. It intentionally evolves independently of bytecode.
pub const WORKFLOW_CONTINUATION_VERSION: u32 = 1;
/// The source-map format version embedded in a workflow module.
pub const WORKFLOW_SOURCE_MAP_VERSION: u32 = 1;
/// The append-only journal entry format version.
pub const WORKFLOW_JOURNAL_VERSION: u32 = 1;
/// The effect broker envelope version. Kept separate so wire-only changes do not invalidate
/// already-snapshotted workflow bytecode.
pub const WORKFLOW_EFFECT_PROTOCOL_VERSION: u32 = 1;

mod workflow_timeline_category;
pub use self::workflow_timeline_category::WorkflowTimelineCategory;

/// Local-slot prefix for compiled node outputs exposed through `steps.<node>.output`.
pub const WORKFLOW_NODE_OUTPUT_PREFIX: &str = "__workflow_vm_node_output:";

/// Wall-clock budget for a provider action that declares no `timeout_seconds`.
///
/// The worker enforces this in process, and the engine arms its deadline backstop from the same
/// value. Both sides read this constant so an action cannot end up with two different deadlines.
pub const DEFAULT_ACTION_TIMEOUT_SECONDS: i64 = 60;

mod workflow_vm_record_kind;
pub use self::workflow_vm_record_kind::WorkflowVmRecordKind;

fn ensure_vm_version(
    record: WorkflowVmRecordKind,
    expected: u32,
    actual: u32,
) -> Result<(), UnsupportedWorkflowVmVersion> {
    if actual == expected {
        Ok(())
    } else {
        Err(UnsupportedWorkflowVmVersion {
            record,
            expected,
            actual,
        })
    }
}

/// Reject an incompatible effect-protocol envelope before handling its payload.
pub fn ensure_effect_protocol_version(actual: u32) -> Result<(), UnsupportedWorkflowVmVersion> {
    if actual == WORKFLOW_EFFECT_PROTOCOL_VERSION {
        Ok(())
    } else {
        Err(UnsupportedWorkflowVmVersion {
            record: WorkflowVmRecordKind::Effect,
            expected: WORKFLOW_EFFECT_PROTOCOL_VERSION,
            actual,
        })
    }
}

mod workflow_instruction;
pub use self::workflow_instruction::WorkflowInstruction;

mod workflow_branch_policy;
pub use self::workflow_branch_policy::WorkflowBranchPolicy;

mod workflow_interrupt_outcome;
pub use self::workflow_interrupt_outcome::WorkflowInterruptOutcome;

mod workflow_frame;
pub use self::workflow_frame::WorkflowFrame;

mod workflow_try_phase;
pub use self::workflow_try_phase::WorkflowTryPhase;

mod workflow_failure_kind;
pub use self::workflow_failure_kind::WorkflowFailureKind;

mod workflow_continuation_status;
pub use self::workflow_continuation_status::WorkflowContinuationStatus;

mod workflow_effect_output;
pub use self::workflow_effect_output::WorkflowEffectOutput;

mod workflow_effect_request;
pub use self::workflow_effect_request::WorkflowEffectRequest;

fn default_await_run_mode() -> String {
    "all".to_string()
}

mod workflow_effect_status;
pub use self::workflow_effect_status::WorkflowEffectStatus;

mod workflow_journal_entry;
pub use self::workflow_journal_entry::WorkflowJournalEntry;

#[cfg(test)]
#[path = "workflow_vm_tests.rs"]
mod tests;

mod unsupported_workflow_vm_version;
pub use unsupported_workflow_vm_version::UnsupportedWorkflowVmVersion;

mod workflow_module;
pub use workflow_module::WorkflowModule;

mod workflow_source_map_entry;
pub use workflow_source_map_entry::WorkflowSourceMapEntry;

mod workflow_vm_branch;
pub use workflow_vm_branch::WorkflowVmBranch;

mod workflow_output_artifact;
pub use workflow_output_artifact::WorkflowOutputArtifact;

mod workflow_pending_interrupt;
pub use workflow_pending_interrupt::WorkflowPendingInterrupt;

mod workflow_vm_interrupt_handler;
pub use workflow_vm_interrupt_handler::WorkflowVmInterruptHandler;

mod workflow_loop_frame;
pub use workflow_loop_frame::WorkflowLoopFrame;

mod workflow_reentry_frame;
pub use workflow_reentry_frame::WorkflowReentryFrame;

mod workflow_failure;
pub use workflow_failure::WorkflowFailure;

mod workflow_try_frame;
pub use workflow_try_frame::WorkflowTryFrame;

mod workflow_map_frame;
pub use workflow_map_frame::WorkflowMapFrame;

mod workflow_indexed_value;
pub use workflow_indexed_value::WorkflowIndexedValue;

mod workflow_fork_frame;
pub use workflow_fork_frame::WorkflowForkFrame;

mod workflow_join_frame;
pub use workflow_join_frame::WorkflowJoinFrame;

mod workflow_race_frame;
pub use workflow_race_frame::WorkflowRaceFrame;

mod workflow_interrupt_frame;
pub use workflow_interrupt_frame::WorkflowInterruptFrame;

mod workflow_compensation_frame;
pub use workflow_compensation_frame::WorkflowCompensationFrame;

mod workflow_invocation_frame;
pub use workflow_invocation_frame::WorkflowInvocationFrame;

mod workflow_debug_frame;
pub use workflow_debug_frame::WorkflowDebugFrame;

mod workflow_continuation;
pub use workflow_continuation::WorkflowContinuation;

mod workflow_vm_cursor;
pub use workflow_vm_cursor::WorkflowVmCursor;

mod workflow_effect_output_event;
pub use workflow_effect_output_event::WorkflowEffectOutputEvent;

mod workflow_effect;
pub use workflow_effect::WorkflowEffect;

mod workflow_journal_record;
pub use workflow_journal_record::WorkflowJournalRecord;
