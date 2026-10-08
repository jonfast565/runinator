//! Workflow activity classification and debug-frame selection.

use super::*;
use std::collections::BTreeMap;

#[test]
fn suspended_effects_keep_provider_work_running_and_classify_true_parks() {
    let action = WorkflowEffectRequest::Action {
        provider: "test".into(),
        function: "run".into(),
        input: Value::Null,
        timeout_seconds: None,
        retry: Default::default(),
        tags: Vec::new(),
        required_labels: BTreeMap::new(),
        workspace_affinity: None,
        execution_profile: None,
        idempotency_key: None,
        function_binding: None,
    };
    let mut effects = vec![
        (
            WorkflowEffectRequest::TimerDelay { seconds: 1 },
            WorkflowEffectStatus::Running,
        ),
        (
            WorkflowEffectRequest::Input {
                prompt: None,
                schema: Value::Null,
            },
            WorkflowEffectStatus::Running,
        ),
        (
            WorkflowEffectRequest::Approval {
                prompt: Value::Null,
                expires_at: None,
            },
            WorkflowEffectStatus::Running,
        ),
        (action.clone(), WorkflowEffectStatus::InputRequired),
        (action.clone(), WorkflowEffectStatus::Requested),
    ];
    for expected in [
        WorkflowStatus::Running,
        WorkflowStatus::InputRequired,
        WorkflowStatus::ApprovalRequired,
        WorkflowStatus::InputRequired,
        WorkflowStatus::Sleeping,
        WorkflowStatus::Parked,
    ] {
        assert_eq!(suspended_workflow_run_status(&effects), expected);
        effects.reverse();
        assert_eq!(suspended_workflow_run_status(&effects), expected);
        effects.reverse();
        effects.pop();
    }
    assert_eq!(
        suspended_workflow_run_status(&[(action, WorkflowEffectStatus::Running)]),
        WorkflowStatus::Running
    );
    assert_eq!(
        suspended_workflow_run_status(&[(
            WorkflowEffectRequest::TimerDelay { seconds: 1 },
            WorkflowEffectStatus::Running
        )]),
        WorkflowStatus::Sleeping
    );
    assert_eq!(
        suspended_workflow_run_status(&[(
            WorkflowEffectRequest::MutexAcquire {
                key: "critical".into(),
            },
            WorkflowEffectStatus::Running
        )]),
        WorkflowStatus::Parked
    );
    assert_eq!(
        suspended_workflow_run_status(&[(
            WorkflowEffectRequest::Approval {
                prompt: Value::Null,
                expires_at: None,
            },
            WorkflowEffectStatus::Running
        )]),
        WorkflowStatus::ApprovalRequired
    );
    assert_eq!(
        suspended_workflow_run_status(&[(
            WorkflowEffectRequest::Input {
                prompt: None,
                schema: Value::Null,
            },
            WorkflowEffectStatus::Running
        )]),
        WorkflowStatus::InputRequired
    );
    let action = WorkflowEffectRequest::Action {
        provider: "test".into(),
        function: "run".into(),
        input: Value::Null,
        timeout_seconds: None,
        retry: Default::default(),
        tags: Vec::new(),
        required_labels: BTreeMap::new(),
        workspace_affinity: None,
        execution_profile: None,
        idempotency_key: None,
        function_binding: None,
    };
    assert_eq!(
        suspended_workflow_run_status(&[(action, WorkflowEffectStatus::InputRequired)]),
        WorkflowStatus::InputRequired
    );
}
#[test]
fn debug_updates_select_the_innermost_frame_and_allow_missing_frames() {
    let mut continuation = WorkflowContinuation::start(Uuid::nil(), 1);
    assert!(latest_debug_frame(&mut continuation).is_none());
    let debug = WorkflowDebugFrame {
        breakpoints: Vec::new(),
        paused: false,
        step_requested: false,
        breakpoint: None,
        run_to_node_id: None,
        pending_failure: None,
        pause_on_failure: false,
        last_output: None,
        speculative: false,
    };
    let loop_frame = WorkflowFrame::Loop(runinator_models::workflow_vm::WorkflowLoopFrame {
        loop_key: "loop".into(),
        body: 0,
        exit: 1,
        index: 0,
        items: Vec::new(),
        results: Vec::new(),
        max_iterations: None,
    });
    continuation.frames.push(loop_frame.clone());
    assert!(latest_debug_frame(&mut continuation).is_none());
    continuation.frames.extend([
        WorkflowFrame::Debug(debug.clone()),
        loop_frame.clone(),
        WorkflowFrame::Debug(debug.clone()),
        loop_frame,
    ]);
    latest_debug_frame(&mut continuation).unwrap().paused = true;
    assert_eq!(continuation.frames[1], WorkflowFrame::Debug(debug.clone()));
    let mut updated = debug;
    updated.paused = true;
    assert_eq!(continuation.frames[3], WorkflowFrame::Debug(updated));
}
