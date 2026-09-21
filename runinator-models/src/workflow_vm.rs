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
mod tests {
    use super::*;

    #[test]
    fn source_map_keeps_graph_cursor_identity() {
        let mut module = WorkflowModule::new(vec![WorkflowInstruction::Return]);
        module.source_map.push(WorkflowSourceMapEntry {
            version: WORKFLOW_SOURCE_MAP_VERSION,
            instruction_start: 0,
            instruction_end: 1,
            node_id: "publish".into(),
            edge_label: Some("next".into()),
            interruptible: true,
            exit_instruction_pointer: Some(1),
        });

        assert_eq!(
            module.graph_location(0).map(|entry| entry.node_id.as_str()),
            Some("publish")
        );
        assert!(module.graph_location(1).is_none());
    }

    #[test]
    fn effect_key_is_stable_for_a_continuation_sequence_and_attempt() {
        let effect = WorkflowEffect {
            version: WORKFLOW_EFFECT_PROTOCOL_VERSION,
            id: Uuid::now_v7(),
            workflow_run_id: Uuid::now_v7(),
            continuation_id: Uuid::nil(),
            sequence: 7,
            attempt: 2,
            node_id: None,
            timeline_category: WorkflowTimelineCategory::User,
            request: WorkflowEffectRequest::Timer { due_at: 1 },
            status: WorkflowEffectStatus::Requested,
            current_executor_replica_id: None,
            last_executor_replica_id: None,
            result: None,
            message: None,
            created_at: 1,
            updated_at: 1,
            finished_at: None,
        };
        assert_eq!(
            effect.idempotency_key(),
            "workflow-effect:00000000-0000-0000-0000-000000000000:7:2"
        );
    }

    #[test]
    fn vm_records_have_pinned_json_shapes() {
        let module = WorkflowModule {
            version: WORKFLOW_VM_VERSION,
            instructions: vec![WorkflowInstruction::Return],
            source_map: vec![WorkflowSourceMapEntry::new(0, 1, "done".into())],
            interrupt_handlers: Vec::new(),
        };
        let continuation = WorkflowContinuation {
            id: Uuid::nil(),
            workflow_run_id: Uuid::nil(),
            module_version: WORKFLOW_VM_VERSION,
            ..WorkflowContinuation::start(Uuid::nil(), WORKFLOW_VM_VERSION)
        };
        let effect = WorkflowEffect {
            version: WORKFLOW_EFFECT_PROTOCOL_VERSION,
            id: Uuid::nil(),
            workflow_run_id: Uuid::nil(),
            continuation_id: Uuid::nil(),
            sequence: 0,
            attempt: 0,
            node_id: None,
            timeline_category: WorkflowTimelineCategory::User,
            request: WorkflowEffectRequest::Timer { due_at: 1 },
            status: WorkflowEffectStatus::Requested,
            current_executor_replica_id: None,
            last_executor_replica_id: None,
            result: None,
            message: None,
            created_at: 0,
            updated_at: 0,
            finished_at: None,
        };
        let journal = WorkflowJournalRecord {
            version: WORKFLOW_JOURNAL_VERSION,
            id: Uuid::nil(),
            workflow_run_id: Uuid::nil(),
            sequence: 0,
            continuation_id: Some(Uuid::nil()),
            effect_id: None,
            timeline_category: WorkflowTimelineCategory::System,
            entry: WorkflowJournalEntry::Entered {
                continuation_id: Uuid::nil(),
                instruction_pointer: 0,
            },
            created_at: 0,
        };

        assert_eq!(
            serde_json::to_string(&module).unwrap(),
            r#"{"version":1,"instructions":[{"op":"return"}],"source_map":[{"version":1,"instruction_start":0,"instruction_end":1,"node_id":"done"}]}"#
        );
        assert_eq!(
            serde_json::to_string(&continuation).unwrap(),
            r#"{"version":1,"id":"00000000-0000-0000-0000-000000000000","workflow_run_id":"00000000-0000-0000-0000-000000000000","module_version":1,"instruction_pointer":0,"stack":[],"locals":{},"next_effect_sequence":0,"status":"runnable","revision":0}"#
        );
        assert_eq!(
            serde_json::to_string(&effect).unwrap(),
            r#"{"version":1,"id":"00000000-0000-0000-0000-000000000000","workflow_run_id":"00000000-0000-0000-0000-000000000000","continuation_id":"00000000-0000-0000-0000-000000000000","sequence":0,"attempt":0,"timeline_category":"user","request":{"type":"timer","due_at":1},"status":"requested","created_at":0,"updated_at":0}"#
        );
        assert_eq!(
            serde_json::to_string(&journal).unwrap(),
            r#"{"version":1,"id":"00000000-0000-0000-0000-000000000000","workflow_run_id":"00000000-0000-0000-0000-000000000000","sequence":0,"continuation_id":"00000000-0000-0000-0000-000000000000","timeline_category":"system","entry":{"type":"entered","continuation_id":"00000000-0000-0000-0000-000000000000","instruction_pointer":0},"created_at":0}"#
        );
    }

    #[test]
    fn timeline_categories_are_owned_by_backend_event_semantics() {
        let workspace = WorkflowEffectOutput::Chunk {
            stream: WORKSPACE_TIMELINE_STREAM.into(),
            content: "{}".into(),
        };
        let ordinary_output = WorkflowEffectOutput::Chunk {
            stream: "stdout".into(),
            content: "hello".into(),
        };

        assert_eq!(
            workspace.timeline_category(),
            WorkflowTimelineCategory::System
        );
        assert_eq!(
            ordinary_output.timeline_category(),
            WorkflowTimelineCategory::User
        );
        assert_eq!(
            WorkflowEffectRequest::Timer { due_at: 1 }.timeline_category(),
            WorkflowTimelineCategory::User
        );
        let user_entries = [
            WorkflowJournalEntry::NodeEntered {
                continuation_id: Uuid::nil(),
                node_id: "node".into(),
            },
            WorkflowJournalEntry::EffectRetryScheduled {
                effect_id: Uuid::nil(),
                attempt: 2,
                available_at: 1,
            },
            WorkflowJournalEntry::Failed {
                continuation_id: Uuid::nil(),
                message: "failed".into(),
                node_id: Some("node".into()),
            },
        ];
        assert!(
            user_entries
                .iter()
                .all(|entry| entry.timeline_category() == WorkflowTimelineCategory::User)
        );

        let system_entries = [
            WorkflowJournalEntry::Entered {
                continuation_id: Uuid::nil(),
                instruction_pointer: 0,
            },
            WorkflowJournalEntry::Transitioned {
                continuation_id: Uuid::nil(),
                instruction_pointer: 1,
            },
            WorkflowJournalEntry::Forked {
                continuation_id: Uuid::nil(),
                children: vec![Uuid::nil()],
                join_key: "join".into(),
            },
            WorkflowJournalEntry::EffectRequested {
                effect_id: Uuid::nil(),
                instruction_pointer: Some(1),
            },
            WorkflowJournalEntry::EffectSettled {
                effect_id: Uuid::nil(),
                status: WorkflowEffectStatus::Succeeded,
            },
            WorkflowJournalEntry::Completed {
                continuation_id: Uuid::nil(),
                value: Value::Null,
            },
            WorkflowJournalEntry::Interrupted {
                continuation_id: Uuid::nil(),
                handler_continuation_id: Uuid::nil(),
                source: InterruptSource::Timer,
            },
            WorkflowJournalEntry::InterruptResolved {
                continuation_id: Uuid::nil(),
                handler_continuation_id: Uuid::nil(),
                outcome: WorkflowInterruptOutcome::Resume {
                    instruction_pointer: 1,
                },
            },
        ];
        assert!(
            system_entries
                .iter()
                .all(|entry| entry.timeline_category() == WorkflowTimelineCategory::System)
        );
    }

    #[test]
    fn incompatible_record_versions_are_explicit_errors() {
        let module = WorkflowModule {
            version: WORKFLOW_VM_VERSION + 1,
            instructions: vec![],
            source_map: vec![],
            interrupt_handlers: vec![],
        };
        let source_map = WorkflowSourceMapEntry {
            version: WORKFLOW_SOURCE_MAP_VERSION + 1,
            instruction_start: 0,
            instruction_end: 1,
            node_id: "node".into(),
            edge_label: None,
            interruptible: false,
            exit_instruction_pointer: None,
        };
        assert_eq!(
            module.ensure_supported().unwrap_err().record,
            WorkflowVmRecordKind::Module
        );
        assert_eq!(
            source_map.ensure_supported().unwrap_err().record,
            WorkflowVmRecordKind::SourceMap
        );
        assert_eq!(
            ensure_effect_protocol_version(WORKFLOW_EFFECT_PROTOCOL_VERSION + 1)
                .unwrap_err()
                .record,
            WorkflowVmRecordKind::Effect
        );
    }

    #[test]
    fn unknown_opcodes_are_decode_errors() {
        let error =
            serde_json::from_str::<WorkflowInstruction>(r#"{"op":"from_future"}"#).unwrap_err();
        assert!(error.to_string().contains("from_future"));
    }

    #[test]
    fn continuation_frames_capture_every_structured_runtime_state() {
        let mut continuation = WorkflowContinuation::start(Uuid::nil(), WORKFLOW_VM_VERSION);
        continuation.frames = vec![
            WorkflowFrame::Loop(WorkflowLoopFrame {
                loop_key: "loop".into(),
                body: 1,
                exit: 2,
                index: 1,
                items: vec![Value::from("item")],
                results: vec![Value::from("result")],
                max_iterations: Some(3),
            }),
            WorkflowFrame::Reentry(WorkflowReentryFrame {
                reentry_key: "retry".into(),
                visits: 2,
                max_visits: 3,
            }),
            WorkflowFrame::Try(WorkflowTryFrame {
                try_key: "try".into(),
                phase: WorkflowTryPhase::Finally,
                catch: Some(3),
                on_timeout: None,
                on_reject: None,
                finally: Some(4),
                pending_failure: Some("original failure".into()),
            }),
            WorkflowFrame::Map(WorkflowMapFrame {
                map_key: "map".into(),
                body: 5,
                exit: 6,
                concurrency: 2,
                next_index: 1,
                items: vec![Value::from("item")],
                results: vec![WorkflowIndexedValue {
                    index: 0,
                    value: Value::from("result"),
                }],
                item: Some(Value::from("item")),
                item_index: Some(0),
            }),
            WorkflowFrame::Fork(WorkflowForkFrame {
                fork_key: "fork".into(),
                parent_id: Uuid::nil(),
                branch_index: 0,
            }),
            WorkflowFrame::Join(WorkflowJoinFrame {
                join_key: "join".into(),
                expected: 2,
                mode: WorkflowBranchPolicy::All,
                arrivals: vec![WorkflowIndexedValue {
                    index: 0,
                    value: Value::from("left"),
                }],
            }),
            WorkflowFrame::Race(WorkflowRaceFrame {
                race_key: "race".into(),
                expected: 2,
                winner_policy: WorkflowBranchPolicy::first_success(),
                winner: Some(Uuid::nil()),
                winner_value: Some(Value::from("winner")),
            }),
            WorkflowFrame::Interrupt(WorkflowInterruptFrame {
                node_start_instruction_pointer: 0,
                node_exit_instruction_pointer: None,
                source: InterruptSource::External,
                interrupted_continuation_id: Uuid::nil(),
                resume_instruction_pointer: 7,
                payload: Value::from("payload"),
                handled_at_instruction_pointers: vec![7],
            }),
            WorkflowFrame::Compensation(Box::new(WorkflowCompensationFrame {
                pending: vec![WorkflowEffectRequest::Timer { due_at: 1 }],
                active: None,
                resume: Some(8),
            })),
            WorkflowFrame::Invocation(WorkflowInvocationFrame {
                module: InvocationModule::new(Default::default()),
                continuation: crate::invocation::InvocationContinuation::start(),
            }),
            WorkflowFrame::Debug(WorkflowDebugFrame {
                breakpoints: vec!["node:publish".into()],
                paused: true,
                step_requested: true,
                breakpoint: Some("node:publish".into()),
                run_to_node_id: Some("node:finish".into()),
                pending_failure: None,
                pause_on_failure: true,
                last_output: Some(Value::from("output")),
                speculative: true,
            }),
        ];

        let encoded = serde_json::to_string(&continuation).unwrap();
        let decoded: WorkflowContinuation = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded, continuation);
        assert!(!encoded.contains("RunCursor"));
        assert!(!encoded.contains("node_run"));
    }
}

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
