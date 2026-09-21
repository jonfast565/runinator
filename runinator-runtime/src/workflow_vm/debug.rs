//! debug behavior for the workflow interpreter.

use super::{InstructionOutcome, transitions};
use runinator_models::workflow_vm::{WorkflowContinuation, WorkflowFailure, WorkflowFrame};
use std::ops::ControlFlow::{Break, Continue};

pub(super) fn take_pending_debug_failure(
    continuation: &mut WorkflowContinuation,
) -> Option<WorkflowFailure> {
    continuation
        .frames
        .iter_mut()
        .rev()
        .find_map(|frame| match frame {
            WorkflowFrame::Debug(frame) if !frame.paused => frame.pending_failure.take(),
            _ => None,
        })
}

pub(super) fn debug_boundary(
    mut continuation: WorkflowContinuation,
    label: &Option<String>,
) -> InstructionOutcome {
    let breakpoint_matches = label.as_deref().is_some_and(|label| {
        continuation.frames.iter().rev().any(|frame| match frame {
            WorkflowFrame::Debug(frame) => {
                frame.run_to_node_id.as_deref() == Some(label)
                    || frame
                        .breakpoints
                        .iter()
                        .any(|breakpoint| breakpoint == label)
            }
            _ => false,
        })
    });
    let mut park_after_boundary = breakpoint_matches;
    if let Some(frame) = continuation
        .frames
        .iter_mut()
        .rev()
        .find_map(|frame| match frame {
            WorkflowFrame::Debug(frame) => Some(frame),
            _ => None,
        })
    {
        if label.as_ref() == frame.run_to_node_id.as_ref() {
            frame.run_to_node_id = None;
        }
        frame.breakpoint = label.clone();
        if frame.step_requested {
            frame.step_requested = false;
            frame.paused = true;
            park_after_boundary = true;
        } else if breakpoint_matches {
            frame.paused = true;
        }
    }
    continuation.instruction_pointer += 1;
    if park_after_boundary {
        return Break(transitions::pause(continuation, "debug-step"));
    }
    Continue(continuation)
}
