use super::*;
use runinator_database::sqlite::SqliteDb;
use runinator_models::{
    orchestration::{IngressRoute, IngressTargetKind},
    pipelines::{PIPELINE_GRAPH_VERSION, Pipeline, PipelineDefaults, PipelineGraph},
    schedules::WorkflowConcurrency,
};
use runinator_store::{DatabaseImpl, roles::DefinitionStore};

fn pipeline(name: &str) -> Pipeline {
    Pipeline {
        id: None,
        name: name.into(),
        key: Some(name.into()),
        namespace: Some("runinator.tests".into()),
        description: None,
        org_id: None,
        enabled: true,
        graph: PipelineGraph {
            version: PIPELINE_GRAPH_VERSION,
            ..Default::default()
        },
        concurrency: WorkflowConcurrency::default(),
        defaults: PipelineDefaults::default(),
        metadata: Value::default(),
        created_at: None,
        updated_at: None,
    }
}

#[tokio::test]
async fn one_unbound_start_claim_wins_for_a_shared_scope_and_key() {
    let path = std::env::temp_dir().join(format!("runinator-ingress-{}.db", Uuid::new_v4()));
    let db = Arc::new(SqliteDb::new(path.to_str().unwrap()).await.unwrap());
    db.run_init_scripts(&Vec::new()).await.unwrap();
    let pipeline_id = db
        .upsert_pipeline(&pipeline("ingress_claim"))
        .await
        .unwrap()
        .id
        .unwrap();
    let service = IngressOperations::new(db);
    let policy = IngressPolicy {
        scope: "release.lifecycle".into(),
        routes: vec![
            IngressRoute {
                event_type: "created".into(),
                lifecycle: IngressLifecycle::Unbound,
                action: IngressAction::Start,
                predicates: vec![],
                intent: None,
            },
            IngressRoute {
                event_type: "reopened".into(),
                lifecycle: IngressLifecycle::Terminal,
                action: IngressAction::Requeue,
                predicates: vec![],
                intent: None,
            },
        ],
        setting_bindings: vec![],
    };
    let event = IngressEvent {
        source: "example".into(),
        event_id: "evt-42".into(),
        event_type: "created".into(),
        correlation_key: "release-42".into(),
        payload: Value::Object(Default::default()),
        provenance: Value::Null,
        occurred_at: None,
    };
    let target = IngressTarget {
        kind: IngressTargetKind::Pipeline,
        id: pipeline_id,
    };
    let admission_id = match service
        .claim_start(None, target.clone(), policy.clone(), &event)
        .await
        .unwrap()
    {
        Some(IngressAdmissionClaim::Acquired(admission)) => admission.id.unwrap(),
        _ => panic!("first claim must acquire"),
    };
    assert!(matches!(
        service
            .claim_start(None, target.clone(), policy.clone(), &event)
            .await
            .unwrap(),
        Some(IngressAdmissionClaim::Existing(_))
    ));
    let pipeline_run_id = Uuid::now_v7();
    assert!(
        service
            .bind_pipeline_run(admission_id, pipeline_run_id)
            .await
            .unwrap()
    );
    assert!(service.settle_pipeline_run(pipeline_run_id).await.unwrap());
    assert!(!service.settle_pipeline_run(pipeline_run_id).await.unwrap());
    let terminal = service
        .store
        .fetch_ingress_admission(None, "release.lifecycle".into(), "release-42".into())
        .await
        .unwrap()
        .unwrap();
    let reopened = IngressEvent {
        event_id: "evt-43".into(),
        event_type: "reopened".into(),
        ..event
    };
    let first = service
        .requeue_terminal_event(&terminal, &policy, &reopened)
        .await
        .unwrap()
        .unwrap();
    assert!(!first.duplicate);
    let duplicate = service
        .requeue_terminal_event(&terminal, &policy, &reopened)
        .await
        .unwrap()
        .unwrap();
    assert!(duplicate.duplicate);
    let different = IngressEvent {
        event_id: "evt-other".into(),
        ..reopened
    };
    assert!(
        service
            .requeue_terminal_event(&terminal, &policy, &different)
            .await
            .unwrap()
            .is_none()
    );
    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn durable_dedup_and_fifo_promotion_survive_released_startup_claim() {
    let path = std::env::temp_dir().join(format!("runinator-ingress-fifo-{}.db", Uuid::new_v4()));
    let db = Arc::new(SqliteDb::new(path.to_str().unwrap()).await.unwrap());
    db.run_init_scripts(&Vec::new()).await.unwrap();
    let pipeline_id = db
        .upsert_pipeline(&pipeline("ingress_fifo"))
        .await
        .unwrap()
        .id
        .unwrap();
    let service = IngressOperations::new(db.clone());
    let policy = IngressPolicy {
        scope: "deploy.lifecycle".into(),
        routes: vec![
            IngressRoute {
                event_type: "created".into(),
                lifecycle: IngressLifecycle::Unbound,
                action: IngressAction::Start,
                predicates: vec![],
                intent: None,
            },
            IngressRoute {
                event_type: "updated".into(),
                lifecycle: IngressLifecycle::Active,
                action: IngressAction::Queue,
                predicates: vec![],
                intent: None,
            },
        ],
        setting_bindings: vec![],
    };
    let initial = IngressEvent {
        source: "test".into(),
        event_id: "one".into(),
        event_type: "created".into(),
        correlation_key: "deploy-7".into(),
        payload: Value::Null,
        provenance: Value::Null,
        occurred_at: None,
    };
    let target = IngressTarget {
        kind: IngressTargetKind::Pipeline,
        id: pipeline_id,
    };
    let admission = match service
        .claim_start(None, target, policy, &initial)
        .await
        .unwrap()
        .unwrap()
    {
        IngressAdmissionClaim::Acquired(value) => value,
        _ => panic!("first start must acquire"),
    };
    let initial_again = service
        .persist_event(
            &admission,
            &initial,
            IngressEventDisposition::Started,
            false,
        )
        .await
        .unwrap();
    assert!(initial_again.duplicate);
    let run_one = Uuid::now_v7();
    service
        .bind_pipeline_run(admission.id.unwrap(), run_one)
        .await
        .unwrap();
    let queued_one = IngressEvent {
        event_id: "two".into(),
        event_type: "updated".into(),
        ..initial.clone()
    };
    let queued_two = IngressEvent {
        event_id: "three".into(),
        event_type: "updated".into(),
        ..initial
    };
    let first = service
        .persist_event(
            &admission,
            &queued_one,
            IngressEventDisposition::Queued,
            true,
        )
        .await
        .unwrap();
    let second = service
        .persist_event(
            &admission,
            &queued_two,
            IngressEventDisposition::Queued,
            true,
        )
        .await
        .unwrap();
    assert_eq!(first.entry.queue_position, Some(1));
    assert_eq!(second.entry.queue_position, Some(2));

    let promotion = db
        .settle_and_promote_ingress_pipeline_run(run_one, Utc::now())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(promotion.event.event_id, "two");
    assert!(
        db.release_ingress_promotion(promotion.claim_token, Utc::now())
            .await
            .unwrap()
    );
    let retried = db
        .claim_queued_ingress_event(Utc::now())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(retried.event.event_id, "two");
    let run_two = Uuid::now_v7();
    assert!(
        db.bind_ingress_pipeline_run(admission.id.unwrap(), run_two, Utc::now())
            .await
            .unwrap()
    );
    assert!(
        db.bind_ingress_event_result(retried.event.id, None, Some(run_two), Utc::now())
            .await
            .unwrap()
    );
    let next = db
        .settle_and_promote_ingress_pipeline_run(run_two, Utc::now())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(next.event.event_id, "three");
    let timeline = db
        .fetch_ingress_events(admission.id.unwrap())
        .await
        .unwrap();
    assert_eq!(timeline.len(), 3);
    let _ = std::fs::remove_file(path);
}
