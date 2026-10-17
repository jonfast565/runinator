use super::*;
use chrono::Utc;
use runinator_broker_core::{EffectMessage, in_memory::InMemoryBroker};
use runinator_comm::EffectCommand;
use runinator_models::{
    revisions::{RevisionSource, WorkflowRevision},
    semver::SemVer,
    types::RuninatorType,
    workflows::{WorkflowDefinition, WorkflowGraph},
};
use runinator_store::{
    DatabaseImpl, EngineStore,
    roles::{DefinitionStore, WorkflowVmStore},
};
use uuid::Uuid;

#[tokio::test]
async fn timer_effect_publishes_a_terminal_result() {
    let path = std::env::temp_dir().join(format!("runinator-infra-effect-{}.db", Uuid::now_v7()));
    let db = Arc::new(
        runinator_database::sqlite::SqliteDb::new(path.to_str().expect("temporary database path"))
            .await
            .unwrap(),
    );
    db.run_init_scripts(&Vec::new()).await.unwrap();
    let broker: Arc<dyn Broker> = Arc::new(InMemoryBroker::new());
    let shutdown = Arc::new(Notify::new());
    let host = tokio::spawn(run_infrastructure_effect_host(
        db,
        broker.clone(),
        shutdown.clone(),
    ));
    let command = command(WorkflowEffectRequest::Timer {
        due_at: Utc::now().timestamp() - 1,
    });
    broker
        .publish_effect(EffectMessage {
            command: command.clone(),
            dedupe_key: None,
            enqueued_at: Utc::now(),
            expires_at: None,
        })
        .await
        .unwrap();
    let delivery =
        tokio::time::timeout(Duration::from_secs(2), broker.receive_effect_result("test"))
            .await
            .unwrap()
            .unwrap();
    assert_eq!(delivery.result.effect_id, command.effect_id);
    assert!(matches!(
        delivery.result.kind,
        runinator_comm::EffectResultKind::Status {
            status: WorkflowEffectStatus::Succeeded,
            ..
        }
    ));
    shutdown.notify_waiters();
    host.await.unwrap();
    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn a_future_timer_arms_a_wake_instead_of_sleeping_in_process() {
    let path = std::env::temp_dir().join(format!("runinator-infra-effect-{}.db", Uuid::now_v7()));
    let db = Arc::new(
        runinator_database::sqlite::SqliteDb::new(path.to_str().expect("temporary database path"))
            .await
            .unwrap(),
    );
    db.run_init_scripts(&Vec::new()).await.unwrap();
    let broker: Arc<dyn Broker> = Arc::new(InMemoryBroker::new());
    let shutdown = Arc::new(Notify::new());
    let host = tokio::spawn(run_infrastructure_effect_host(
        db,
        broker.clone(),
        shutdown.clone(),
    ));
    // an hour out: holding a task open for this is exactly what the wake channel replaces.
    let due_at = Utc::now() + chrono::Duration::hours(1);
    let command = command(WorkflowEffectRequest::Timer {
        due_at: due_at.timestamp(),
    });
    broker
        .publish_effect(EffectMessage {
            command: command.clone(),
            dedupe_key: None,
            enqueued_at: Utc::now(),
            expires_at: None,
        })
        .await
        .unwrap();

    let delivery = tokio::time::timeout(Duration::from_secs(2), broker.receive_wake("test"))
        .await
        .expect("a future timer should arm a wake")
        .unwrap();
    assert_eq!(delivery.command.effect_id(), Some(command.effect_id));
    assert_eq!(delivery.command.due_at().timestamp(), due_at.timestamp());
    // the result is stamped at the due instant, not at arming time, so a late relay records
    // the settlement when the effect actually completed.
    assert_eq!(
        delivery
            .command
            .effect_result()
            .expect("timer wake must carry a result")
            .timestamp
            .timestamp(),
        due_at.timestamp()
    );
    assert!(matches!(
        delivery
            .command
            .effect_result()
            .expect("timer wake must carry a result")
            .kind,
        runinator_comm::EffectResultKind::Status {
            status: WorkflowEffectStatus::Succeeded,
            ..
        }
    ));

    // and nothing is settled yet: the effect completes only when the wake comes due.
    assert!(
        tokio::time::timeout(
            Duration::from_millis(200),
            broker.receive_effect_result("test")
        )
        .await
        .is_err(),
        "a future timer must not settle at arming time"
    );

    shutdown.notify_waiters();
    host.await.unwrap();
    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn a_future_approval_expiry_arms_a_timed_out_wake() {
    let path = std::env::temp_dir().join(format!("runinator-infra-effect-{}.db", Uuid::now_v7()));
    let db = Arc::new(
        runinator_database::sqlite::SqliteDb::new(path.to_str().expect("temporary database path"))
            .await
            .unwrap(),
    );
    db.run_init_scripts(&Vec::new()).await.unwrap();
    let broker: Arc<dyn Broker> = Arc::new(InMemoryBroker::new());
    let shutdown = Arc::new(Notify::new());
    let host = tokio::spawn(run_infrastructure_effect_host(
        db,
        broker.clone(),
        shutdown.clone(),
    ));
    let expires_at = Utc::now() + chrono::Duration::hours(4);
    let command = command(WorkflowEffectRequest::Approval {
        prompt: Default::default(),
        expires_at: Some(expires_at.timestamp()),
    });
    broker
        .publish_effect(EffectMessage {
            command: command.clone(),
            dedupe_key: None,
            enqueued_at: Utc::now(),
            expires_at: None,
        })
        .await
        .unwrap();

    let delivery = tokio::time::timeout(Duration::from_secs(2), broker.receive_wake("test"))
        .await
        .expect("an approval expiry should arm a wake")
        .unwrap();
    assert_eq!(delivery.command.effect_id(), Some(command.effect_id));
    assert!(matches!(
        delivery
            .command
            .effect_result()
            .expect("approval wake must carry a result")
            .kind,
        runinator_comm::EffectResultKind::Status {
            status: WorkflowEffectStatus::TimedOut,
            ..
        }
    ));

    shutdown.notify_waiters();
    host.await.unwrap();
    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn an_expired_mutex_wait_returns_timed_out() {
    let path = std::env::temp_dir().join(format!("runinator-infra-effect-{}.db", Uuid::now_v7()));
    let db =
        runinator_database::sqlite::SqliteDb::new(path.to_str().expect("temporary database path"))
            .await
            .unwrap();
    let command = command(WorkflowEffectRequest::MutexAcquire {
        key: "creds-sync".into(),
    });

    let result = execute_mutex(
        &db,
        &command,
        "creds-sync",
        Duration::from_secs(10),
        Some(Utc::now() - chrono::Duration::seconds(1)),
    )
    .await;
    assert!(matches!(
        result.kind,
        runinator_comm::EffectResultKind::Status {
            status: WorkflowEffectStatus::TimedOut,
            ..
        }
    ));
    let _ = std::fs::remove_file(path);
}

fn child_run_output(result: &EffectResult) -> runinator_models::value::Value {
    match &result.kind {
        runinator_comm::EffectResultKind::Status { output, .. } => output
            .clone()
            .expect("child run status result carries an output payload"),
        other => panic!("expected a status result, got {other:?}"),
    }
}

/// A `wait` subflow is a synchronous child with a return path, so a child that ends in a non-success
/// terminal state settles the subflow effect with the matching failure status. Without this the
/// caller swallowed child failures down the success edge and its authored `on_failure` edge was dead.
#[tokio::test]
async fn a_failed_wait_child_settles_the_subflow_effect_as_failed() {
    let path = std::env::temp_dir().join(format!("runinator-failed-child-{}.db", Uuid::now_v7()));
    let db = Arc::new(
        runinator_database::sqlite::SqliteDb::new(path.to_str().unwrap())
            .await
            .unwrap(),
    );
    db.run_init_scripts(&Vec::new()).await.unwrap();

    let cipher = SecretCipher::new("child-run-failure");
    let workflow = db
        .upsert_workflow(&revisioned_workflow(runinator_models::json!({})))
        .await
        .unwrap();
    let workflow_id = workflow.id.unwrap();

    let waiting = tokio::spawn({
        let db = db.clone();
        let cipher = cipher.clone();
        async move {
            execute_child_run(
                &cipher,
                db.as_ref(),
                &command(WorkflowEffectRequest::Timer { due_at: 0 }),
                ChildRunRequest {
                    workflow_id,
                    workflow_revision: None,
                    workflow_revision_digest: None,
                    input: runinator_models::value::Value::Null,
                    wait: true,
                    run_name: None,
                },
            )
            .await
        }
    });

    // The child run is created by `execute_child_run`; nothing drives it in this harness, so settle
    // it to a failed terminal state by hand once it exists and let the waiting call observe it.
    let child_id = loop {
        if let Some(run) = db
            .fetch_workflow_runs_for_workflow(workflow_id)
            .await
            .unwrap()
            .into_iter()
            .next()
        {
            break run.id;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    };
    db.settle_workflow_vm_run(
        child_id,
        runinator_models::workflows::WorkflowStatus::Failed,
        Some("boom".into()),
    )
    .await
    .unwrap();

    let result = waiting.await.unwrap().unwrap();
    let runinator_comm::EffectResultKind::Status {
        status, message, ..
    } = &result.kind
    else {
        panic!("expected a status result");
    };
    assert_eq!(*status, WorkflowEffectStatus::Failed);
    let message = message
        .as_deref()
        .expect("a failed child carries a message");
    assert!(
        message.contains(&child_id.to_string()),
        "message: {message}"
    );
    assert!(message.contains("failed"), "message: {message}");
    assert!(message.contains("boom"), "message: {message}");
    // The output payload still reports the child's terminal status for debugging.
    let output = child_run_output(&result);
    assert_eq!(
        output["status"],
        runinator_models::value::Value::from("failed")
    );

    let _ = std::fs::remove_file(path);
}

#[test]
fn a_successful_wait_child_settles_the_subflow_effect_as_succeeded() {
    use runinator_models::workflows::WorkflowStatus;
    assert_eq!(
        child_terminal_effect_status(WorkflowStatus::Succeeded),
        WorkflowEffectStatus::Succeeded
    );
    assert_eq!(
        child_terminal_effect_status(WorkflowStatus::TimedOut),
        WorkflowEffectStatus::TimedOut
    );
    assert_eq!(
        child_terminal_effect_status(WorkflowStatus::Canceled),
        WorkflowEffectStatus::Canceled
    );
}

fn command(request: WorkflowEffectRequest) -> EffectCommand {
    EffectCommand {
        version: runinator_models::workflow_vm::WORKFLOW_EFFECT_PROTOCOL_VERSION,
        command_id: Uuid::now_v7(),
        effect_id: Uuid::now_v7(),
        workflow_run_id: Uuid::now_v7(),
        continuation_id: Uuid::now_v7(),
        attempt: 0,
        request,
        executor: EffectExecutor::Infrastructure,
        target: Default::default(),
        trace_id: Uuid::now_v7(),
        trace_context: Default::default(),
        idempotency_key: Uuid::now_v7().to_string(),
        notification_delivery_id: None,
    }
}

fn revisioned_workflow(metadata: runinator_models::value::Value) -> WorkflowDefinition {
    WorkflowDefinition {
        output_type: Default::default(),
        id: None,
        name: "child".into(),
        key: Some("child".into()),
        namespace: Some("acme.billing".into()),
        org_id: None,
        version: SemVer::new(1, 0, 0),
        enabled: true,
        input_type: RuninatorType::Any,
        definition: WorkflowGraph::from_value(runinator_models::json!({
            "start": "start",
            "metadata": metadata,
            "nodes": [
                { "id": "start", "kind": "start", "transitions": { "next": { "$node": "end" } } },
                { "id": "end", "kind": "end" }
            ]
        }))
        .unwrap(),
        created_at: None,
        updated_at: None,
    }
}

async fn capture_revision(
    db: &runinator_database::sqlite::SqliteDb,
    workflow: &WorkflowDefinition,
) -> WorkflowRevision {
    let revision = WorkflowRevision {
        output_type: Default::default(),
        id: Uuid::nil(),
        workflow_id: workflow.id.unwrap(),
        revision: 0,
        digest: WorkflowRevision::content_digest(
            workflow.version,
            &workflow.input_type,
            &workflow.definition,
        ),
        version: workflow.version,
        name: workflow.name.clone(),
        input_type: workflow.input_type.clone(),
        definition: workflow.definition.clone(),
        source: RevisionSource::Api,
        actor_id: None,
        actor_kind: "test".into(),
        note: None,
        created_at: None,
    };
    db.insert_workflow_revision(&revision)
        .await
        .unwrap()
        .unwrap()
}

#[tokio::test]
async fn pinned_child_run_uses_the_selected_revision_not_the_current_head() {
    let path = std::env::temp_dir().join(format!("runinator-pinned-child-{}.db", Uuid::now_v7()));
    let db = Arc::new(
        runinator_database::sqlite::SqliteDb::new(path.to_str().unwrap())
            .await
            .unwrap(),
    );
    db.run_init_scripts(&Vec::new()).await.unwrap();

    let cipher = SecretCipher::new("child-run-instance");
    let setting = crate::services::SettingOperations::new(db.clone())
        .with_cipher(cipher.clone())
        .configure(crate::services::SettingConfiguration {
            org_id: None,
            kind: runinator_models::settings::SettingKind::Config,
            scope: "child".into(),
            name: "label".into(),
            value: "from-instance".into(),
            schema: None,
            expires_at: None,
        })
        .await
        .unwrap();
    let binding = runinator_models::settings::SettingBinding {
        kind: runinator_models::settings::SettingKind::Config,
        reference: runinator_models::artifacts::ArtifactRef::current(
            runinator_models::artifacts::ArtifactKind::Setting,
            setting.id,
            Some(runinator_models::artifacts::ArtifactPath::new(
                Some("child".into()),
                "label",
            )),
        ),
    };
    let first = db
        .upsert_workflow(&revisioned_workflow(
            runinator_models::json!({ "generation": 1, "artifact_refs": { "settings": [binding] } }),
        ))
        .await
        .unwrap();
    let first_revision = capture_revision(&db, &first).await;

    let mut second = revisioned_workflow(runinator_models::json!({ "generation": 2 }));
    second.id = first.id;
    let second = db.upsert_workflow(&second).await.unwrap();
    let _second_revision = capture_revision(&db, &second).await;

    let result = execute_child_run(
        &cipher,
        db.as_ref(),
        &command(WorkflowEffectRequest::Timer { due_at: 0 }),
        ChildRunRequest {
            workflow_id: first.id.unwrap(),
            workflow_revision: Some(first_revision.revision),
            workflow_revision_digest: Some(&first_revision.digest),
            input: runinator_models::value::Value::Null,
            wait: false,
            run_name: None,
        },
    )
    .await
    .unwrap();
    let output = child_run_output(&result);
    let child_id = output["run_id"].as_str().unwrap().parse().unwrap();
    let child = db.fetch_workflow_run(child_id).await.unwrap().unwrap();
    assert_eq!(
        child.workflow_snapshot.unwrap().definition.metadata["generation"],
        runinator_models::value::Value::Number(1.into())
    );

    let continuation = db
        .fetch_workflow_continuations(child_id)
        .await
        .unwrap()
        .remove(0);
    assert_eq!(
        continuation.locals.get("config"),
        Some(&runinator_models::json!({
            "child": { "label": "from-instance" }
        }))
    );
    let _ = std::fs::remove_file(path);
}
