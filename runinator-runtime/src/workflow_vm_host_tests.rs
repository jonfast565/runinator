//! durable effect targeting and settlement regressions.

use std::collections::BTreeMap;

use runinator_models::{
    value::Value, workflow_vm::WorkflowEffectRequest, workflows::WorkflowRetry,
    workspaces::WorkspaceAffinity,
};

use super::*;

#[test]
fn workspace_affinity_freezes_the_stable_instance_in_the_effect_target() {
    let affinity = WorkspaceAffinity {
        workspace_id: Uuid::now_v7(),
        worker_instance_id: "desktop-a".into(),
        local_key: "admissions/example/source/2-workspace".into(),
        attempt: 2,
        version: 4,
    };
    let request = WorkflowEffectRequest::Action {
        provider: "git".into(),
        function: "run".into(),
        input: Value::Null,
        timeout_seconds: None,
        retry: WorkflowRetry::default(),
        tags: Vec::new(),
        required_labels: BTreeMap::from([("pool".into(), "local".into())]),
        workspace_affinity: Some(Value::from(serde_json::to_value(affinity).unwrap())),
        execution_profile: None,
        idempotency_key: None,
        function_binding: None,
    };

    let ActionTarget::Labels { selector } = effect_target(&request).unwrap() else {
        panic!("workspace action must be label-targeted")
    };
    assert_eq!(
        selector.get(WORKSPACE_INSTANCE_LABEL),
        Some(&"desktop-a".into())
    );
    assert_eq!(selector.get("pool"), Some(&"local".into()));
}

fn receipt(status: WorkflowEffectStatus) -> WorkflowEffect {
    WorkflowEffect {
        version: WORKFLOW_EFFECT_PROTOCOL_VERSION,
        id: Uuid::now_v7(),
        workflow_run_id: Uuid::now_v7(),
        continuation_id: Uuid::now_v7(),
        sequence: 0,
        attempt: 0,
        node_id: None,
        timeline_category: WorkflowEffectRequest::TimerDelay { seconds: 1 }.timeline_category(),
        request: WorkflowEffectRequest::TimerDelay { seconds: 1 },
        status,
        current_executor_replica_id: None,
        last_executor_replica_id: None,
        result: None,
        message: None,
        created_at: 0,
        updated_at: 0,
        finished_at: None,
    }
}

#[test]
fn settled_receipts_preserve_values_and_failure_classification() {
    let mut effect = receipt(WorkflowEffectStatus::Succeeded);
    let effect_id = effect.id;
    assert_eq!(
        settled_effect_result(&mut effect, effect_id).unwrap(),
        Ok(Value::Null)
    );
    effect.result = Some(Value::from("settled"));
    assert_eq!(
        settled_effect_result(&mut effect, effect_id).unwrap(),
        Ok(Value::from("settled"))
    );
    assert_eq!(
        effect.request,
        WorkflowEffectRequest::TimerDelay { seconds: 1 }
    );

    for (status, kind, fallback) in [
        (
            WorkflowEffectStatus::Failed,
            WorkflowFailureKind::Failed,
            "effect failed",
        ),
        (
            WorkflowEffectStatus::Rejected,
            WorkflowFailureKind::Rejected,
            "effect rejected",
        ),
        (
            WorkflowEffectStatus::TimedOut,
            WorkflowFailureKind::TimedOut,
            "effect timed out",
        ),
        (
            WorkflowEffectStatus::Canceled,
            WorkflowFailureKind::Canceled,
            "effect canceled",
        ),
    ] {
        let mut effect = receipt(status);
        let effect_id = effect.id;
        assert_eq!(
            settled_effect_result(&mut effect, effect_id).unwrap(),
            Err(WorkflowFailure::new(kind, fallback))
        );
        effect.message = Some("original message".into());
        assert_eq!(
            settled_effect_result(&mut effect, effect_id).unwrap(),
            Err(WorkflowFailure::new(kind, "original message"))
        );
    }
}

#[test]
fn unsettled_receipts_keep_the_missing_effect_error_and_payload() {
    for status in [
        WorkflowEffectStatus::Requested,
        WorkflowEffectStatus::Running,
        WorkflowEffectStatus::InputRequired,
    ] {
        let mut effect = receipt(status);
        effect.result = Some(Value::from("pending"));
        effect.message = Some("pending message".into());
        let effect_id = Uuid::now_v7();
        let error = settled_effect_result(&mut effect, effect_id).unwrap_err();
        assert_eq!(
            error.to_string(),
            WORKFLOW_VM_EFFECT_MISSING
                .error(format!("effect {effect_id} was claimed before settlement"))
                .to_string()
        );
        assert_eq!(effect.result, Some(Value::from("pending")));
        assert_eq!(effect.message.as_deref(), Some("pending message"));
    }
}
