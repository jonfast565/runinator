//! interpreter and durable-boundary regressions.

use super::effects::resolve_effect_request;
use super::interrupts::{interrupt_handler_continuation, resolve_interrupt};
use super::*;
use runinator_models::interrupt::{InterruptMode, InterruptSource};
use runinator_models::value::Value;
use runinator_models::workflow_vm::{
    WorkflowContinuation, WorkflowContinuationStatus, WorkflowDebugFrame, WorkflowEffectRequest,
    WorkflowFailure, WorkflowFailureKind, WorkflowFrame, WorkflowInstruction,
    WorkflowInterruptOutcome, WorkflowModule,
};
use runinator_models::{
    orchestration::GateKind,
    workflows::{
        WorkflowDefinition, WorkflowGraph, WorkflowNode, WorkflowNodeKind, WorkflowNodeRef,
        WorkflowTransitions,
    },
};
use runinator_workflows::compile_workflow_module;
use uuid::Uuid;

fn continuation() -> WorkflowContinuation {
    WorkflowContinuation::start(Uuid::now_v7(), 1)
}

fn debug_continuation(breakpoints: Vec<&str>, pause_on_failure: bool) -> WorkflowContinuation {
    let mut continuation = continuation();
    continuation
        .frames
        .push(WorkflowFrame::Debug(WorkflowDebugFrame {
            breakpoints: breakpoints.into_iter().map(str::to_string).collect(),
            paused: false,
            step_requested: false,
            breakpoint: None,
            run_to_node_id: None,
            pending_failure: None,
            pause_on_failure,
            last_output: None,
            speculative: false,
        }));
    continuation
}

fn interrupt_module() -> WorkflowModule {
    // [0] enter    [1] check    [2] effect    [3] return
    // [4] handler: const  [5] resume(mode)
    let mut module = WorkflowModule::new(vec![
        WorkflowInstruction::EnterNode {
            node_id: "call".into(),
        },
        WorkflowInstruction::CheckInterrupt {
            handlers: vec![runinator_models::workflow_vm::WorkflowVmInterruptHandler {
                source: InterruptSource::External,
                target: 4,
                timer_id: None,
                interval_seconds: None,
            }],
        },
        WorkflowInstruction::Effect {
            request: WorkflowEffectRequest::TimerDelay { seconds: 1 },
        },
        WorkflowInstruction::Return,
        WorkflowInstruction::Const {
            value: Value::from("handled"),
        },
        WorkflowInstruction::ResumeInterrupt {
            mode: InterruptMode::Resume,
        },
    ]);
    module.source_map = vec![runinator_models::workflow_vm::WorkflowSourceMapEntry {
        version: runinator_models::workflow_vm::WORKFLOW_SOURCE_MAP_VERSION,
        instruction_start: 0,
        instruction_end: 4,
        node_id: "call".into(),
        edge_label: None,
        interruptible: true,
        exit_instruction_pointer: Some(3),
    }];
    module
}

mod effects;
mod execution;
mod interrupts;
mod invocation;
mod parallel;
mod structured;
